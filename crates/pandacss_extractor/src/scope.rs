//! Same-file static evaluator. Answers "is this identifier a Panda import (or
//! a local shadowing one)?" and "does it resolve to a literal?", matching
//! ts-evaluator: same-file const/let/var with a literal initializer, never
//! mutated, never an import.
//!
//! Member access and array indexing happen in `literal::expression_to_literal`
//! once an identifier resolves to an Object/Array — this module only resolves
//! whole identifiers. Pure callables (`f()`, IIFEs, imported helpers) are
//! lowered/applied via [`crate::pure_fn`] from [`Resolver::resolve_pure_call`].

use std::cell::RefCell;
use std::path::PathBuf;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, IdentifierReference, PropertyKey,
    VariableDeclarator,
};
use oxc_semantic::{Semantic, SemanticBuilder, SymbolFlags, SymbolId};
use oxc_span::GetSpan;
use pandacss_shared::{
    CssFactory, FIRST_THAT_WORKS_FN, FIRST_THAT_WORKS_MIN_MEMBERS, format_first_that_works,
};
use pandacss_tokens::{TokenCategory, TokenDictionary};
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::SmallVec;

use crate::cross_file::{CrossFileContext, ExportEntry};
use crate::deferred_value::{self, DeferredValue};
use crate::extract::{CrossFileDependency, UnresolvedCrossFileDependency};
use crate::literal::expression_to_literal;
use crate::matcher::is_css_prop_name;
use crate::matcher::{MatchCategory, MatchedImport, Matchers};
use crate::pure_fn::{
    OwnedPureFn, apply_pure_fn, fold_call_args, lower_callable_expr, lower_function,
};
use crate::runtime_literals::runtime_literals;
use crate::style_tree::{
    StyleTree, expression_to_style_tree, into_project_literal, literal_to_style_tree,
    project_literal, style_tree_depends_on_condition, style_tree_has_open_value,
    style_tree_has_runtime_branch,
};
use crate::{
    ImportBindingFacts, ImportRecord, ImportSpecifierKind, ImportedRecipeFold,
    ImportedRecipeFoldKind, Literal, TokenRef,
};

pub(crate) type PatternRawTransformFn<'a> =
    dyn FnMut(&str, &Literal) -> Result<Option<Literal>, crate::Diagnostic> + 'a;
pub(crate) type PatternRawTransformCell<'a> = RefCell<&'a mut PatternRawTransformFn<'a>>;

/// Resolve an imported recipe's `.raw(props)` — `(factory, config, props)`.
/// Supplied by the project layer, which owns the config needed to merge styles.
pub(crate) type RecipeRawResolveFn<'a> =
    dyn FnMut(&str, &Literal, &Literal) -> Option<Literal> + 'a;
pub(crate) type RecipeRawResolveCell<'a> = RefCell<&'a mut RecipeRawResolveFn<'a>>;

/// Per-file symbol/scope index plus a memo of resolved literal values. Also
/// resolves Panda `token()` / `token.var()` calls through the supplied
/// [`TokenDictionary`], using the alias table to map local names back to
/// their `tokens`-category import.
pub(crate) struct Resolver<'a, 'cb> {
    semantic: Semantic<'a>,
    // PERF(port): FxHashMap keys are u32 newtypes — SipHash overhead is waste.
    cache: RefCell<FxHashMap<SymbolId, ResolutionState>>,
    /// Same-file [`StyleTree`] memo (spans). Literal cache stays encode-shaped.
    /// Cross-file stays Literal-only — see `design-notes/style-tree.md`.
    style_cache: RefCell<FxHashMap<SymbolId, StyleResolutionState>>,
    /// Memo of lowered pure callables. Separate from [`Self::cache`] so a bare
    /// function binding stays non-Literal while `f()` can still fold.
    fn_cache: RefCell<FxHashMap<SymbolId, PureFnResolutionState>>,
    deferred_cache: RefCell<FxHashMap<SymbolId, Option<DeferredValue>>>,
    deferred_in_flight: RefCell<FxHashSet<SymbolId>>,
    aliases: FxHashMap<&'a str, &'a MatchedImport>,
    matchers: Option<&'a Matchers>,
    tokens: Option<&'a TokenDictionary>,
    /// Config class-name prefix used to build `positionTry(...)` dashed-idents
    /// byte-identically to the emitter/transform. Empty for no prefix.
    prefix: &'a str,
    cross_file: Option<&'a CrossFileContext<'a>>,
    source_path: Option<PathBuf>,
    line_index: Option<&'a crate::LineIndex<'a>>,
    diagnostics: RefCell<Vec<crate::Diagnostic>>,
    token_refs: RefCell<Vec<TokenRef>>,
    imported_recipe_folds: RefCell<Vec<ImportedRecipeFold>>,
    /// Cross-file modules read during this file's extraction (nested re-export /
    /// imported-alias modules included), with the source hash folded.
    cross_file_deps: RefCell<FxHashMap<PathBuf, Option<u64>>>,
    /// Cross-file requests that did not resolve during this extraction.
    unresolved_cross_file_deps: RefCell<FxHashSet<(PathBuf, String)>>,
    pattern_raw_transform: Option<&'cb PatternRawTransformCell<'cb>>,
    recipe_raw_resolve: Option<&'cb RecipeRawResolveCell<'cb>>,
}

struct TokenCallResolution {
    value: String,
    ref_path: String,
    token_path: Option<String>,
    needs_css_var: bool,
}

/// `InProgress` guards against cycles like `const a = b; const b = a;`.
#[derive(Clone)]
enum ResolutionState {
    InProgress,
    Resolved(Literal),
    Unresolvable,
}

/// Cycle-guarded [`StyleTree`] memo state.
#[derive(Clone)]
enum StyleResolutionState {
    InProgress,
    Resolved(StyleTree),
    Unresolvable,
}

/// `InProgress` guards against a pure fn calling itself (directly, or once
/// pure-fn bodies are allowed to contain calls, transitively).
#[derive(Clone)]
enum PureFnResolutionState {
    InProgress,
    Resolved(OwnedPureFn),
    Unresolvable,
}

/// Construction bag for [`Resolver::build`] / [`Resolver::build_with_cross_file_lookup`].
pub(crate) struct ResolverBuildInput<'a, 'cb> {
    pub program: &'a oxc_ast::ast::Program<'a>,
    pub matched: &'a [MatchedImport],
    pub matchers: Option<&'a Matchers>,
    pub tokens: Option<&'a TokenDictionary>,
    pub prefix: &'a str,
    pub cross_file: Option<&'a CrossFileContext<'a>>,
    pub source_path: Option<PathBuf>,
    pub line_index: Option<&'a crate::LineIndex<'a>>,
    pub pattern_raw_transform: Option<&'cb PatternRawTransformCell<'cb>>,
    pub recipe_raw_resolve: Option<&'cb RecipeRawResolveCell<'cb>>,
}

impl<'a, 'cb> Resolver<'a, 'cb> {
    // === Construction & Initialization ===

    pub(crate) fn build(input: ResolverBuildInput<'a, 'cb>) -> Self {
        Self::build_from_input(input)
    }

    /// Like [`Self::build`], but named for callers that already have a
    /// type-erased `&dyn CrossFileLookup` (see `cross_file.rs`).
    pub(crate) fn build_with_cross_file_lookup(input: ResolverBuildInput<'a, 'cb>) -> Self {
        Self::build_from_input(input)
    }

    fn build_from_input(input: ResolverBuildInput<'a, 'cb>) -> Self {
        let ResolverBuildInput {
            program,
            matched,
            matchers,
            tokens,
            prefix,
            cross_file,
            source_path,
            line_index,
            pattern_raw_transform,
            recipe_raw_resolve,
        } = input;
        let semantic = SemanticBuilder::new().build(program).semantic;
        Self {
            semantic,
            cache: RefCell::default(),
            style_cache: RefCell::default(),
            fn_cache: RefCell::default(),
            deferred_cache: RefCell::default(),
            deferred_in_flight: RefCell::default(),
            aliases: matched.iter().map(|m| (m.alias.as_str(), m)).collect(),
            matchers,
            tokens,
            prefix,
            cross_file,
            source_path,
            line_index,
            diagnostics: RefCell::default(),
            token_refs: RefCell::default(),
            imported_recipe_folds: RefCell::default(),
            cross_file_deps: RefCell::default(),
            unresolved_cross_file_deps: RefCell::default(),
            pattern_raw_transform,
            recipe_raw_resolve,
        }
    }

    // === Result Extraction ===

    pub(crate) fn take_diagnostics(&self) -> Vec<crate::Diagnostic> {
        std::mem::take(&mut self.diagnostics.borrow_mut())
    }

    pub(crate) fn cross_file_context(&self) -> Option<&CrossFileContext<'a>> {
        self.cross_file
    }

    /// Token paths resolved from `token()` / `token.var()` calls, with spans.
    /// Folding lowers a call to its value/var and erases the path, so this is
    /// the only place to recover it — consumed by on-demand tooling
    /// (`usages`), not the build path.
    pub(crate) fn take_token_refs(&self) -> Vec<TokenRef> {
        std::mem::take(&mut self.token_refs.borrow_mut())
    }

    /// Static calls on imported recipes, for the transform to rewrite.
    pub(crate) fn take_imported_recipe_folds(&self) -> Vec<ImportedRecipeFold> {
        std::mem::take(&mut self.imported_recipe_folds.borrow_mut())
    }

    pub(crate) fn take_cross_file_deps(&self) -> Vec<CrossFileDependency> {
        let mut deps = std::mem::take(&mut *self.cross_file_deps.borrow_mut())
            .into_iter()
            .map(|(path, source_hash)| CrossFileDependency {
                path: path.to_string_lossy().into_owned(),
                source_hash,
            })
            .collect::<Vec<_>>();
        deps.sort_by(|a, b| a.path.cmp(&b.path));
        deps
    }

    pub(crate) fn take_unresolved_cross_file_deps(&self) -> Vec<UnresolvedCrossFileDependency> {
        let mut deps = std::mem::take(&mut *self.unresolved_cross_file_deps.borrow_mut())
            .into_iter()
            .map(|(from_file, specifier)| UnresolvedCrossFileDependency {
                from_file: from_file.to_string_lossy().into_owned(),
                specifier,
            })
            .collect::<Vec<_>>();
        deps.sort_by(|a, b| {
            a.from_file
                .cmp(&b.from_file)
                .then_with(|| a.specifier.cmp(&b.specifier))
        });
        deps
    }

    pub(crate) fn record_cross_file_resolution(
        &self,
        resolution: &crate::cross_file::CrossFileResolution,
    ) {
        let mut deps = self.cross_file_deps.borrow_mut();
        if let Some(path) = &resolution.path {
            deps.insert(path.clone(), resolution.source_hash);
        }
        for (path, source_hash) in &resolution.provenance {
            deps.insert(path.clone(), *source_hash);
        }
        self.unresolved_cross_file_deps
            .borrow_mut()
            .extend(resolution.unresolved.iter().cloned());
    }

    // === Accessors ===

    pub(crate) fn semantic(&self) -> &Semantic<'a> {
        &self.semantic
    }

    pub(crate) fn import_binding_facts(&self, imports: &[ImportRecord]) -> Vec<ImportBindingFacts> {
        imports
            .iter()
            .flat_map(|record| &record.specifiers)
            .map(|specifier| {
                let references = self
                    .semantic
                    .scoping()
                    .get_root_binding(specifier.local.as_str().into())
                    .map(|symbol_id| {
                        self.semantic
                            .symbol_references(symbol_id)
                            .map(|reference| {
                                crate::span_from_oxc(
                                    self.semantic
                                        .nodes()
                                        .get_node(reference.node_id())
                                        .kind()
                                        .span(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ImportBindingFacts {
                    local: specifier.local.clone(),
                    references,
                }
            })
            .collect()
    }

    // === Pure Function Resolution ===

    /// Fold a pure local/imported callable: `f()`, `(() => 'x')()`, etc.
    pub(crate) fn resolve_pure_call(&self, call: &CallExpression<'_>) -> Option<Literal> {
        if call.optional {
            return None;
        }
        let func = self.lookup_callable(&call.callee)?;
        let args = fold_call_args(call, Some(self))?;
        apply_pure_fn(&func, &args)
    }

    /// Root-scope pure fn lookup used when collecting re-exports.
    pub(crate) fn lookup_root_pure_fn(&self, name: &str) -> Option<OwnedPureFn> {
        let symbol_id = self.semantic.scoping().get_root_binding(name.into())?;
        self.lookup_pure_fn_symbol(symbol_id)
    }

    pub(crate) fn lookup_callable(&self, callee: &Expression<'_>) -> Option<OwnedPureFn> {
        match callee.get_inner_expression() {
            Expression::Identifier(ident) => {
                let symbol_id = self.symbol_for_identifier(ident)?;
                self.lookup_pure_fn_symbol(symbol_id)
            }
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                lower_callable_expr(callee, Some(self))
            }
            _ => None,
        }
    }

    fn lookup_pure_fn_symbol(&self, symbol_id: SymbolId) -> Option<OwnedPureFn> {
        if let Some(state) = self.fn_cache.borrow().get(&symbol_id).cloned() {
            return match state {
                PureFnResolutionState::Resolved(func) => Some(func),
                PureFnResolutionState::InProgress | PureFnResolutionState::Unresolvable => None,
            };
        }
        self.fn_cache
            .borrow_mut()
            .insert(symbol_id, PureFnResolutionState::InProgress);
        let result = self.compute_pure_fn_symbol(symbol_id);
        let state = match &result {
            Some(func) => PureFnResolutionState::Resolved(func.clone()),
            None => PureFnResolutionState::Unresolvable,
        };
        self.fn_cache.borrow_mut().insert(symbol_id, state);
        result
    }

    fn compute_pure_fn_symbol(&self, symbol_id: SymbolId) -> Option<OwnedPureFn> {
        let scoping = self.semantic.scoping();
        let flags = scoping.symbol_flags(symbol_id);

        if flags.contains(SymbolFlags::Import) {
            return self.resolve_import_pure_fn(symbol_id);
        }
        if scoping.symbol_is_mutated(symbol_id) {
            return None;
        }

        let decl_node = self.semantic.symbol_declaration(symbol_id);
        match decl_node.kind() {
            AstKind::VariableDeclarator(declarator) => {
                let init = declarator.init.as_ref()?;
                match &declarator.id {
                    BindingPattern::BindingIdentifier(id)
                        if id.symbol_id.get() == Some(symbol_id) =>
                    {
                        lower_callable_expr(init, Some(self))
                    }
                    _ => None,
                }
            }
            AstKind::Function(func) => lower_function(func, Some(self)),
            _ => None,
        }
    }

    fn resolve_import_pure_fn(&self, symbol_id: SymbolId) -> Option<OwnedPureFn> {
        self.resolve_import_entry(symbol_id)
            .and_then(|entry| match entry {
                ExportEntry::PureFn(func) => Some(func),
                ExportEntry::Literal(_)
                | ExportEntry::StyleFallback { .. }
                | ExportEntry::Deferred(_)
                | ExportEntry::Recipe(_) => None,
            })
    }

    // === Identifier & Symbol Resolution ===

    /// `Some(symbol_id)` when the identifier binds to a declaration in
    /// this file. `None` for free/global references.
    pub(crate) fn symbol_for_identifier(
        &self,
        ident: &IdentifierReference<'_>,
    ) -> Option<SymbolId> {
        let reference_id = ident.reference_id.get()?;
        self.semantic
            .scoping()
            .get_reference(reference_id)
            .symbol_id()
    }

    /// Same-file `const`/`let`/`var` initializer when the binding is not an
    /// import and has not been assigned after declaration. Destructuring
    /// and function bindings return `None`.
    #[must_use]
    pub(crate) fn unmutated_binding_init(&self, symbol_id: SymbolId) -> Option<&Expression<'_>> {
        let scoping = self.semantic.scoping();
        if scoping
            .symbol_flags(symbol_id)
            .contains(SymbolFlags::Import)
            || scoping.symbol_is_mutated(symbol_id)
        {
            return None;
        }
        let AstKind::VariableDeclarator(declarator) =
            self.semantic.symbol_declaration(symbol_id).kind()
        else {
            return None;
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol_id) => {
                declarator.init.as_ref()
            }
            _ => None,
        }
    }

    /// `true` when `expr` is a component's own `css` / `*Css` prop: `{ css: cssProp }`,
    /// `{ bodyCss }` or `props.css`. Panda extracts that prop where the component is used.
    pub(crate) fn is_forwarded_css_prop(&self, expr: &Expression<'_>) -> bool {
        match expr.get_inner_expression() {
            Expression::Identifier(ident) => self
                .symbol_for_identifier(ident)
                .is_some_and(|symbol| self.is_destructured_css_prop(symbol)),
            Expression::StaticMemberExpression(member) => {
                is_css_prop_name(&member.property.name)
                    && matches!(&member.object, Expression::Identifier(object)
                        if self.symbol_for_identifier(object).is_some_and(|symbol| self.is_props_param(symbol)))
            }
            _ => false,
        }
    }

    fn is_destructured_css_prop(&self, symbol_id: SymbolId) -> bool {
        if self.semantic.scoping().symbol_is_mutated(symbol_id) {
            return false;
        }
        let pattern = match self.semantic.symbol_declaration(symbol_id).kind() {
            AstKind::FormalParameter(param) if self.is_component_props(param) => &param.pattern,
            AstKind::VariableDeclarator(declarator) => match &declarator.init {
                Some(Expression::Identifier(init))
                    if self
                        .symbol_for_identifier(init)
                        .is_some_and(|symbol| self.is_props_param(symbol)) =>
                {
                    &declarator.id
                }
                _ => return false,
            },
            _ => return false,
        };
        let BindingPattern::ObjectPattern(object) = pattern else {
            return false;
        };
        object.properties.iter().any(|property| {
            let binding = match &property.value {
                BindingPattern::AssignmentPattern(assignment) => &assignment.left,
                value => value,
            };
            matches!(binding, BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol_id))
                && binding_property_key(&property.key, property.computed, Some(self))
                    .is_some_and(|key| is_css_prop_name(&key))
        })
    }

    /// A plain first parameter, like `props` in `function Card(props)`.
    fn is_props_param(&self, symbol_id: SymbolId) -> bool {
        !self.semantic.scoping().symbol_is_mutated(symbol_id)
            && matches!(self.semantic.symbol_declaration(symbol_id).kind(), AstKind::FormalParameter(param)
            if self.is_component_props(param) && matches!(param.pattern, BindingPattern::BindingIdentifier(_)))
    }

    /// The first parameter of a component, whose call sites are JSX that Panda extracts.
    fn is_component_props(&self, param: &oxc_ast::ast::FormalParameter<'_>) -> bool {
        let nodes = self.semantic.nodes();
        let params_id = nodes.parent_id(param.node_id.get());
        let AstKind::FormalParameters(params) = nodes.kind(params_id) else {
            return false;
        };
        params
            .items
            .first()
            .is_some_and(|first| first.span == param.span)
            && self.is_component_function(nodes.parent_id(params_id))
    }

    /// Named like a component (`function Card`, `const Card = () => …`), wrapped in
    /// `memo` / `forwardRef` / Qwik's `component$`, or an anonymous default export.
    fn is_component_function(&self, function_id: oxc_semantic::NodeId) -> bool {
        let nodes = self.semantic.nodes();
        let own_name = match nodes.kind(function_id) {
            AstKind::Function(function) => function.id.as_ref().map(|id| id.name.as_str()),
            AstKind::ArrowFunctionExpression(_) => None,
            _ => return false,
        };
        if let Some(name) = own_name {
            return is_component_name(name);
        }
        match nodes.parent_kind(function_id) {
            AstKind::VariableDeclarator(declarator) => matches!(&declarator.id,
                BindingPattern::BindingIdentifier(id) if is_component_name(&id.name)),
            AstKind::CallExpression(call) => {
                let callee = match call.callee.get_inner_expression() {
                    Expression::Identifier(ident) => ident.name.as_str(),
                    Expression::StaticMemberExpression(member) => member.property.name.as_str(),
                    _ => return false,
                };
                matches!(callee, "memo" | "forwardRef" | "component$")
            }
            AstKind::ExportDefaultDeclaration(_) => true,
            _ => false,
        }
    }

    /// `true` iff the identifier resolves to an `import` specifier. Free
    /// (unresolved) names also return `true` — they're usually globals or
    /// implicit imports the binder can't see, and alias lookup by name
    /// downstream is authoritative.
    pub(crate) fn is_import_binding(&self, ident: &IdentifierReference<'_>) -> bool {
        let Some(symbol_id) = self.symbol_for_identifier(ident) else {
            return true;
        };
        self.semantic
            .scoping()
            .symbol_flags(symbol_id)
            .contains(SymbolFlags::Import)
    }

    // === Token Call Resolution ===

    /// Resolve `token('path')` / `token.var('path')` to its dictionary value.
    /// Mirrors the JS extractor's `maybe-box-node.ts`.
    pub(crate) fn resolve_token_call(&self, call: &CallExpression<'_>) -> Option<Literal> {
        let dict = self.tokens?;
        let (path, is_var, fallback) = self.token_call_parts(call)?;

        let Some(resolution) = token_call_resolution(dict, &path, is_var, fallback.as_deref())
        else {
            self.token_refs.borrow_mut().push(TokenRef {
                path,
                span: crate::span_from_oxc(call.span),
                needs_css_var: is_var,
                is_var,
                value: None,
            });
            return None;
        };

        if dict.is_deprecated(&resolution.ref_path) {
            self.record_deprecated_token(&resolution.ref_path, call.span);
        }

        self.token_refs.borrow_mut().push(TokenRef {
            path: resolution.ref_path,
            span: crate::span_from_oxc(call.span),
            needs_css_var: resolution.needs_css_var,
            is_var,
            value: Some(resolution.value.clone()),
        });

        // Known token path → keep it with the value; synthetic/alias-only
        // resolutions fall back to a plain string.
        Some(if let Some(path) = resolution.token_path {
            Literal::Token {
                path,
                value: resolution.value,
            }
        } else {
            Literal::String(resolution.value)
        })
    }

    /// Fold a bare css value-factory call (`positionTry`, `keyframes`) to its
    /// generated name. Plain import binding only; class factories and
    /// `.raw(...)`/member forms return `None`.
    pub(crate) fn resolve_css_value_factory_call(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<Literal> {
        self.resolve_css_value_factory_style_tree(call)
            .and_then(into_project_literal)
    }

    pub(crate) fn resolve_css_value_factory_style_tree(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<StyleTree> {
        let Expression::Identifier(ident) = &call.callee else {
            return None;
        };
        let matched = self.aliases.get(ident.name.as_str())?;
        if matched.category != MatchCategory::Css || !self.is_import_binding(ident) {
            return None;
        }
        let factory = CssFactory::from_name(&matched.name)?;
        if !factory.folds_as_css_value() {
            return None;
        }

        let arg = call.arguments.first()?.as_expression()?;
        let arg = expression_to_style_tree(arg, Some(self))?;
        let names = runtime_literals(&arg, Some(self.source_text()))
            .into_iter()
            .filter_map(|value| match value {
                Literal::Object(_) => Some(factory.ident(&value.to_json(), self.prefix)),
                Literal::String(name) if factory.has_named_form() => Some(
                    pandacss_shared::position_try_named_ident(&name, self.prefix),
                ),
                _ => None,
            })
            .map(Literal::String)
            .collect::<Vec<_>>();
        let name = literal_to_style_tree(Literal::from_alternatives(names)?);
        Some(if style_tree_depends_on_condition(&arg) {
            StyleTree::OpenWithFallback {
                span: crate::span_from_oxc(call.span),
                fallback: Box::new(name),
            }
        } else {
            name
        })
    }

    pub(crate) fn source_text(&self) -> &str {
        self.semantic.source_text()
    }

    pub(crate) fn resolved_token_call_path(&self, call: &CallExpression<'_>) -> Option<String> {
        let dict = self.tokens?;
        let (path, is_var, fallback) = self.token_call_parts(call)?;
        token_call_resolution(dict, &path, is_var, fallback.as_deref())
            .map(|result| result.ref_path)
    }

    pub(crate) fn token_call_path(&self, call: &CallExpression<'_>) -> Option<String> {
        let (path, _, _) = self.token_call_parts(call)?;
        Some(path)
    }

    /// Resolved value a `token()` call inlines to; `None` if unresolvable.
    pub(crate) fn token_call_value(&self, call: &CallExpression<'_>) -> Option<String> {
        let dict = self.tokens?;
        let (path, is_var, fallback) = self.token_call_parts(call)?;
        token_call_resolution(dict, &path, is_var, fallback.as_deref()).map(|res| res.value)
    }

    pub(crate) fn token_call_is_var(&self, call: &CallExpression<'_>) -> bool {
        self.token_call_parts(call)
            .is_some_and(|(_, is_var, _)| is_var)
    }

    pub(crate) fn token_call_needs_css_var(&self, call: &CallExpression<'_>) -> bool {
        let Some(dict) = self.tokens else {
            return false;
        };
        let Some((path, is_var, fallback)) = self.token_call_parts(call) else {
            return false;
        };
        token_call_resolution(dict, &path, is_var, fallback.as_deref())
            .is_some_and(|result| result.needs_css_var)
    }

    fn token_call_parts(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<(String, bool, Option<String>)> {
        let (token_ident, is_var) = match &call.callee {
            Expression::Identifier(id) => (id, false),
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = &member.object else {
                    return None;
                };
                if member.property.name.as_str() != "var" {
                    return None;
                }
                (id, true)
            }
            _ => return None,
        };

        let matched = self.aliases.get(token_ident.name.as_str())?;
        if matched.category != MatchCategory::Tokens {
            return None;
        }
        if !self.is_import_binding(token_ident) {
            return None;
        }

        let path_arg = call.arguments.first()?.as_expression()?;
        let (Literal::String(path) | Literal::Token { value: path, .. }) =
            expression_to_literal(path_arg, Some(self))?
        else {
            return None;
        };

        let fallback = call
            .arguments
            .get(1)
            .and_then(|a| a.as_expression())
            .and_then(|e| expression_to_literal(e, Some(self)))
            .and_then(|l| match l {
                Literal::String(s) | Literal::Token { value: s, .. } => Some(s),
                _ => None,
            });

        Some((path, is_var, fallback))
    }

    fn record_deprecated_token(&self, path: &str, span: oxc_span::Span) {
        let span = crate::span_from_oxc(span);
        if self.diagnostics.borrow().iter().any(|diagnostic| {
            diagnostic.code == crate::diagnostic_codes::DEPRECATED_TOKEN_USED
                && diagnostic.span == Some(span)
        }) {
            return;
        }
        let location = self
            .line_index
            .map(|idx| idx.locate_range(span.start, span.end));
        let mut diagnostic = crate::Diagnostic::warning(
            crate::diagnostic_codes::DEPRECATED_TOKEN_USED,
            format!("token \"{path}\" is deprecated"),
        );
        diagnostic.span = Some(span);
        diagnostic.location = location;
        self.diagnostics.borrow_mut().push(diagnostic);
    }

    pub(crate) fn resolve_identifier(&self, ident: &IdentifierReference<'_>) -> Option<Literal> {
        let symbol_id = self.symbol_for_identifier(ident)?;
        self.resolve_symbol(symbol_id)
    }

    /// Same-file [`StyleTree`] for a binding (keeps conditional spans).
    pub(crate) fn resolve_identifier_style_tree(
        &self,
        ident: &IdentifierReference<'_>,
    ) -> Option<StyleTree> {
        let symbol_id = self.symbol_for_identifier(ident)?;
        self.resolve_symbol_style_tree(symbol_id)
    }

    pub(crate) fn resolve_root_name(&self, name: &str) -> Option<Literal> {
        let symbol_id = self.semantic.scoping().get_root_binding(name.into())?;
        self.resolve_symbol(symbol_id)
    }

    /// Capture a pattern-dependent export without executing host callbacks.
    #[must_use]
    pub(crate) fn resolve_deferred_root(&self, name: &str) -> Option<DeferredValue> {
        let symbol = self.semantic.scoping().get_root_binding(name.into())?;
        self.resolve_deferred_symbol(symbol)
    }

    /// Capture a pattern-dependent binding using its semantic identity.
    #[must_use]
    pub(crate) fn resolve_deferred_identifier(
        &self,
        ident: &IdentifierReference<'_>,
    ) -> Option<DeferredValue> {
        self.resolve_deferred_symbol(self.symbol_for_identifier(ident)?)
    }

    fn resolve_deferred_symbol(&self, symbol: SymbolId) -> Option<DeferredValue> {
        if let Some(cached) = self.deferred_cache.borrow().get(&symbol) {
            return cached.clone();
        }
        if !self.deferred_in_flight.borrow_mut().insert(symbol) {
            return None;
        }
        let value = self
            .capture_deferred_symbol(symbol)
            .filter(DeferredValue::needs_pattern);
        self.deferred_in_flight.borrow_mut().remove(&symbol);
        self.deferred_cache
            .borrow_mut()
            .insert(symbol, value.clone());
        value
    }

    fn capture_deferred_symbol(&self, symbol: SymbolId) -> Option<DeferredValue> {
        let scoping = self.semantic.scoping();
        if scoping.symbol_is_mutated(symbol) {
            return None;
        }
        if scoping.symbol_flags(symbol).contains(SymbolFlags::Import) {
            return match self.resolve_import_entry(symbol)? {
                ExportEntry::Deferred(value) => Some(value),
                ExportEntry::Literal(value) => Some(DeferredValue::Literal(value)),
                ExportEntry::StyleFallback { style_value, .. } => Some(DeferredValue::Fallback(
                    Box::new(DeferredValue::Literal(style_value)),
                )),
                ExportEntry::Recipe(_) | ExportEntry::PureFn(_) => None,
            };
        }
        let AstKind::VariableDeclarator(declarator) =
            self.semantic.symbol_declaration(symbol).kind()
        else {
            return None;
        };
        let source = deferred_value::lower(declarator.init.as_ref()?, self);
        let path = deferred_value::binding_path(&declarator.id, symbol, self)?;
        if path.is_empty() {
            Some(source)
        } else {
            Some(DeferredValue::Binding {
                source: Box::new(source),
                path,
            })
        }
    }

    /// Resolve a root binding while retaining dynamic style fallbacks.
    #[must_use]
    pub(crate) fn resolve_root_style_tree(&self, name: &str) -> Option<StyleTree> {
        let symbol_id = self.semantic.scoping().get_root_binding(name.into())?;
        self.resolve_symbol_style_tree(symbol_id)
    }

    fn resolve_symbol(&self, symbol_id: SymbolId) -> Option<Literal> {
        if let Some(state) = self.cache.borrow().get(&symbol_id).cloned() {
            return match state {
                ResolutionState::Resolved(lit) => Some(lit),
                ResolutionState::InProgress | ResolutionState::Unresolvable => None,
            };
        }
        self.cache
            .borrow_mut()
            .insert(symbol_id, ResolutionState::InProgress);
        let result = self.compute_symbol(symbol_id);
        let state = match &result {
            Some(lit) => ResolutionState::Resolved(lit.clone()),
            None => ResolutionState::Unresolvable,
        };
        self.cache.borrow_mut().insert(symbol_id, state);
        result
    }

    fn resolve_symbol_style_tree(&self, symbol_id: SymbolId) -> Option<StyleTree> {
        if let Some(state) = self.style_cache.borrow().get(&symbol_id).cloned() {
            return match state {
                StyleResolutionState::Resolved(tree) => Some(tree),
                StyleResolutionState::InProgress | StyleResolutionState::Unresolvable => None,
            };
        }
        self.style_cache
            .borrow_mut()
            .insert(symbol_id, StyleResolutionState::InProgress);
        let result = self.compute_symbol_style_tree(symbol_id);
        let state = match &result {
            Some(tree) => StyleResolutionState::Resolved(tree.clone()),
            None => StyleResolutionState::Unresolvable,
        };
        self.style_cache.borrow_mut().insert(symbol_id, state);
        result
    }

    fn compute_symbol_style_tree(&self, symbol_id: SymbolId) -> Option<StyleTree> {
        let scoping = self.semantic.scoping();
        let flags = scoping.symbol_flags(symbol_id);

        if flags.contains(SymbolFlags::Import) {
            // Rehydrate from Literal (`Conditional` → `Branches`, no foreign spans).
            let anchor = crate::span_from_oxc(scoping.symbol_span(symbol_id));
            return match self.resolve_import_entry(symbol_id)? {
                ExportEntry::Literal(value) => Some(literal_to_style_tree(value)),
                ExportEntry::StyleFallback { style_value, .. } => {
                    Some(StyleTree::OpenWithFallback {
                        span: anchor,
                        fallback: Box::new(literal_to_style_tree(style_value)),
                    })
                }
                ExportEntry::Deferred(value) => Some(value.resolve(self, anchor)),
                ExportEntry::PureFn(_) | ExportEntry::Recipe(_) => None,
            };
        }
        if scoping.symbol_is_mutated(symbol_id) {
            return None;
        }

        let decl_node = self.semantic.symbol_declaration(symbol_id);
        match decl_node.kind() {
            AstKind::VariableDeclarator(declarator) if flags.intersects(SymbolFlags::Variable) => {
                self.resolve_declarator_style_tree(declarator, symbol_id)
            }
            AstKind::TSEnumDeclaration(decl) => {
                Some(literal_to_style_tree(resolve_enum_as_object(decl)))
            }
            AstKind::FormalParameter(param) => self.resolve_param_style_tree(param, symbol_id),
            _ => None,
        }
    }

    fn compute_symbol(&self, symbol_id: SymbolId) -> Option<Literal> {
        let scoping = self.semantic.scoping();
        let flags = scoping.symbol_flags(symbol_id);

        if flags.contains(SymbolFlags::Import) {
            return self.resolve_import_symbol(symbol_id);
        }
        // We take a single-assignment stance everywhere, so mutation always
        // invalidates folding — `enum X { … }; X = …` is legal JS, so this
        // check applies to enum symbols too.
        if scoping.symbol_is_mutated(symbol_id) {
            return None;
        }

        let decl_node = self.semantic.symbol_declaration(symbol_id);
        match decl_node.kind() {
            AstKind::VariableDeclarator(declarator) if flags.intersects(SymbolFlags::Variable) => {
                self.resolve_declarator(declarator, symbol_id)
            }
            AstKind::TSEnumDeclaration(decl) => Some(resolve_enum_as_object(decl)),
            AstKind::FormalParameter(param) => self.resolve_param(param, symbol_id),
            _ => None,
        }
    }

    /// Walk from an import-bound symbol up to its `ImportDeclaration` to
    /// recover `(specifier, imported_name)`, then delegate to the cross-file
    /// resolver. Default/namespace imports return `None`.
    fn resolve_import_symbol(&self, symbol_id: SymbolId) -> Option<Literal> {
        match self.resolve_import_entry(symbol_id)? {
            ExportEntry::Literal(lit) => Some(lit),
            ExportEntry::StyleFallback { known_value, .. } => known_value,
            ExportEntry::Deferred(value) => {
                let anchor = crate::span_from_oxc(self.semantic.scoping().symbol_span(symbol_id));
                let tree = value.resolve(self, anchor);
                tree.is_static().then(|| project_literal(&tree)).flatten()
            }
            // A recipe is a function, not a value — only `.raw(props)` resolves it.
            ExportEntry::PureFn(_) | ExportEntry::Recipe(_) => None,
        }
    }

    fn resolve_import_entry(&self, symbol_id: SymbolId) -> Option<ExportEntry> {
        let cross_file = self.cross_file?;
        let from_file = self.source_path.as_ref()?;

        let decl_node = self.semantic.symbol_declaration(symbol_id);
        let nodes = self.semantic.nodes();
        let mut import_module: Option<&str> = None;
        let mut imported_name: Option<&str> = None;

        for kind in std::iter::once(decl_node.kind()).chain(
            nodes
                .ancestors(decl_node.id())
                .map(oxc_semantic::AstNode::kind),
        ) {
            match kind {
                AstKind::ImportSpecifier(spec) => {
                    // `import { x as y }` — resolve by exported name (`x`).
                    imported_name = Some(spec.imported.name().as_str());
                }
                AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_) => {
                    return None;
                }
                AstKind::ImportDeclaration(decl) => {
                    import_module = Some(decl.source.value.as_str());
                    break;
                }
                _ => {}
            }
        }

        let module = import_module?;
        let name = imported_name?;
        let resolution = cross_file.resolve_named_export(
            from_file,
            module,
            name,
            self.matchers,
            self.tokens,
            self.prefix,
        );
        self.record_cross_file_resolution(&resolution);
        resolution.entry
    }

    // === Raw Style & Special Call Resolution ===

    pub(crate) fn resolve_raw_style_call(&self, call: &CallExpression<'_>) -> Option<Literal> {
        let (name, category) = self.match_raw_style_call(call)?;
        if category == MatchCategory::Css {
            return into_project_literal(self.css_raw_style_tree(call)?);
        }
        let style = match call.arguments.first() {
            Some(arg) => expression_to_literal(arg.as_expression()?, Some(self))?,
            None => Literal::Object(Vec::new()),
        };

        if category != MatchCategory::Pattern {
            return Some(style);
        }
        self.pattern_raw_styles(name, &style)
    }

    /// Run `pattern.raw(props)` through the host. Without one, a pattern's output is
    /// unknown; its props are not its styles.
    pub(crate) fn pattern_raw_styles(&self, pattern: &str, props: &Literal) -> Option<Literal> {
        let transform = self.pattern_raw_transform?;
        match (transform.borrow_mut())(pattern, props) {
            Ok(styles) => styles,
            Err(diagnostic) => {
                self.diagnostics.borrow_mut().push(diagnostic);
                None
            }
        }
    }

    /// The variant props of a recipe call: none, or one static object.
    fn recipe_call_props(&self, call: &CallExpression<'_>) -> Option<Literal> {
        match call.arguments.as_slice() {
            [] => Some(Literal::Object(Vec::new())),
            [arg] => expression_to_literal(arg.as_expression()?, Some(self)),
            _ => None,
        }
    }

    /// The inline `cva`/`sva` an import binding resolves to in its defining file.
    fn imported_recipe(
        &self,
        binding: &IdentifierReference<'_>,
    ) -> Option<crate::cross_file::ExportedRecipe> {
        // Panda's own `.raw` surfaces are handled by `resolve_raw_style_call`.
        if !self.is_import_binding(binding) || self.aliases.contains_key(binding.name.as_str()) {
            return None;
        }
        let symbol_id = self.symbol_for_identifier(binding)?;
        match self.resolve_import_entry(symbol_id)? {
            ExportEntry::Recipe(recipe) => Some(recipe),
            _ => None,
        }
    }

    fn push_imported_recipe_fold(&self, call: &CallExpression<'_>, kind: ImportedRecipeFoldKind) {
        let span = crate::span_from_oxc(call.span);
        let mut folds = self.imported_recipe_folds.borrow_mut();
        if !folds.iter().any(|fold| fold.span == span) {
            folds.push(ImportedRecipeFold {
                object_literal_context: crate::transform_facts::object_literal_context(
                    call,
                    &self.semantic,
                ),
                span,
                kind,
            });
        }
    }

    /// The definition file precomputes its class strings independently, so a
    /// `.raw` we can't resolve here would return one at runtime.
    fn report_dynamic_imported_raw(&self, call: &CallExpression<'_>, name: &str) {
        let span = crate::span_from_oxc(call.span);
        let mut diagnostic = crate::Diagnostic::warning(
            crate::diagnostic_codes::IMPORTED_RECIPE_RAW_DYNAMIC,
            format!(
                "`{name}.raw(...)` needs statically known variants because `{name}` is defined in \
                 another file. It will return a class string, not a style object. Pass literal \
                 variant values, or move the composition into the file that defines `{name}`."
            ),
        );
        diagnostic.span = Some(span);
        diagnostic.location = self
            .line_index
            .map(|idx| idx.locate_range(span.start, span.end));
        self.diagnostics.borrow_mut().push(diagnostic);
    }

    /// Fold `button.raw(props)` where `button` is an imported inline
    /// `cva`/`sva`. The definition file precomputes its class strings, so its
    /// runtime `raw` would return a string — resolving here keeps the object.
    pub(crate) fn resolve_imported_recipe_raw_call(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<Literal> {
        let resolve = self.recipe_raw_resolve?;
        let (object, path) = flatten_static_member_path(&call.callee)?;
        if path.as_slice() != ["raw"] {
            return None;
        }
        let recipe = self.imported_recipe(object)?;
        let styles = self
            .recipe_call_props(call)
            .and_then(|props| (resolve.borrow_mut())(&recipe.factory, &recipe.config, &props));
        let Some(styles) = styles else {
            if !recipe.stays_at_runtime {
                self.report_dynamic_imported_raw(call, object.name.as_str());
            }
            return None;
        };
        if !recipe.stays_at_runtime {
            self.push_imported_recipe_fold(call, ImportedRecipeFoldKind::Raw(styles.clone()));
        }
        Some(styles)
    }

    pub(crate) fn resolve_conditional_imported_raw_style_tree(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<StyleTree> {
        let (object, path) = flatten_static_member_path(&call.callee)?;
        if path.as_slice() != ["raw"] || !self.imported_recipe(object)?.stays_at_runtime {
            return None;
        }
        self.resolve_imported_recipe_raw_call(call)
            .map(|styles| StyleTree::OpenWithFallback {
                span: crate::span_from_oxc(call.span),
                fallback: Box::new(literal_to_style_tree(styles)),
            })
    }

    /// Record a plain `button(props)` call where `button` is an imported inline
    /// `cva` or `sva` and the props are static.
    pub(crate) fn resolve_imported_recipe_call(&self, call: &CallExpression<'_>) {
        if self.recipe_raw_resolve.is_none() {
            return;
        }
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return;
        };
        let Some(recipe) = self.imported_recipe(callee) else {
            return;
        };
        if recipe.depends_on_condition || (recipe.factory != "cva" && recipe.factory != "sva") {
            return;
        }
        let Some(props) = self.recipe_call_props(call) else {
            return;
        };
        self.push_imported_recipe_fold(
            call,
            ImportedRecipeFoldKind::Call {
                factory: recipe.factory,
                definition: recipe.config,
                props,
            },
        );
    }

    /// [`StyleTree`] for a `.raw(...)` arg. Pattern transform: project → transform → rehydrate.
    pub(crate) fn resolve_raw_style_call_style_tree(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<StyleTree> {
        let (name, category) = self.match_raw_style_call(call)?;
        if category == MatchCategory::Css {
            return self.css_raw_style_tree(call);
        }
        let tree = match call.arguments.first() {
            Some(arg) => expression_to_style_tree(arg.as_expression()?, Some(self))?,
            None => literal_to_style_tree(Literal::Object(Vec::new())),
        };

        if category != MatchCategory::Pattern {
            return Some(tree);
        }
        // The pattern sees concrete props; a runtime branch or unknown value would be
        // flattened away, so the call has to stay.
        if !tree.is_static() {
            return Some(StyleTree::Open {
                span: crate::span_from_oxc(call.span),
            });
        }

        let style = project_literal(&tree)?;
        self.pattern_raw_styles(name, &style)
            .map(literal_to_style_tree)
    }

    /// Merging several styles needs the config, so that stays at runtime and encode covers them all.
    fn css_raw_style_tree(&self, call: &CallExpression<'_>) -> Option<StyleTree> {
        let mut layers = Vec::with_capacity(call.arguments.len());
        let mut has_unknown = false;
        for argument in &call.arguments {
            match argument
                .as_expression()
                .and_then(|expr| expression_to_style_tree(expr, Some(self)))
            {
                Some(tree) => collect_layers(tree, &mut layers),
                None => has_unknown = true,
            }
        }
        match (layers.len(), has_unknown) {
            (0, true) => None,
            (0, false) => Some(literal_to_style_tree(Literal::Object(Vec::new()))),
            (1, false) => layers.pop(),
            _ => Some(StyleTree::OpenWithFallback {
                span: crate::span_from_oxc(call.span),
                fallback: Box::new(StyleTree::Branches(layers)),
            }),
        }
    }

    /// Fold `firstThatWorks('75%', 'min(60rem, 100%)')` to the written value form.
    ///
    /// One dynamic member leaves the whole property open; emitting only the
    /// baseline would make the build disagree with the runtime.
    pub(crate) fn resolve_first_that_works_call(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<Literal> {
        if !self.is_first_that_works_callee(call) {
            return None;
        }
        if call.arguments.len() < FIRST_THAT_WORKS_MIN_MEMBERS {
            self.report_first_that_works(
                call,
                crate::diagnostic_codes::FIRST_THAT_WORKS_ARITY_INVALID,
                format!(
                    "`firstThatWorks()` needs at least {FIRST_THAT_WORKS_MIN_MEMBERS} values; one value has \
                     nothing to fall back to."
                ),
            );
            return None;
        }

        let mut members = Vec::with_capacity(call.arguments.len());
        for argument in &call.arguments {
            let value = expression_to_literal(argument.as_expression()?, Some(self))?;
            let Some(text) = value.to_css_value_text() else {
                self.report_first_that_works(
                    call,
                    crate::diagnostic_codes::FIRST_THAT_WORKS_MEMBER_INVALID,
                    "Every `firstThatWorks()` value must be a single CSS value. Objects, arrays, \
                     booleans, and null have no declaration form."
                        .to_owned(),
                );
                return None;
            };
            members.push(text);
        }
        Some(Literal::String(format_first_that_works(
            members.iter().map(String::as_str),
        )))
    }

    fn report_first_that_works(&self, call: &CallExpression<'_>, code: &str, message: String) {
        let span = crate::span_from_oxc(call.span);
        let mut diagnostic = crate::Diagnostic::error(code, message);
        diagnostic.span = Some(span);
        diagnostic.location = self
            .line_index
            .map(|idx| idx.locate_range(span.start, span.end));
        self.diagnostics.borrow_mut().push(diagnostic);
    }

    /// Whether a callee is Panda's own `firstThatWorks` import: the named
    /// binding (renamed or not) or the namespace member `p.firstThatWorks`.
    /// A local of the same name or another module's export is left alone.
    fn is_first_that_works_callee(&self, call: &CallExpression<'_>) -> bool {
        let (binding, kind) = match &call.callee {
            Expression::Identifier(ident) => (ident, ImportSpecifierKind::Named),
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(object) = &member.object else {
                    return false;
                };
                if member.property.name != FIRST_THAT_WORKS_FN {
                    return false;
                }
                (object, ImportSpecifierKind::Namespace)
            }
            _ => return false,
        };
        let Some(matched) = self.aliases.get(binding.name.as_str()) else {
            return false;
        };
        matched.category == MatchCategory::Css
            && matched.kind == kind
            && (kind == ImportSpecifierKind::Namespace || matched.name == FIRST_THAT_WORKS_FN)
            && self.is_import_binding(binding)
    }

    /// Match a Panda `.raw(...)` call → `(name, category)`.
    pub(crate) fn match_raw_style_call<'s>(
        &'s self,
        call: &'s CallExpression<'_>,
    ) -> Option<(&'s str, MatchCategory)> {
        let matchers = self.matchers?;
        let Expression::StaticMemberExpression(_) = &call.callee else {
            return None;
        };
        let (object, path) = flatten_static_member_path(&call.callee)?;
        let matched = self.aliases.get(object.name.as_str())?;
        if !self.is_import_binding(object) {
            return None;
        }

        let name = match matched.kind {
            ImportSpecifierKind::Named => {
                if path.as_slice() != ["raw"] || !matched.category.supports_raw() {
                    return None;
                }
                matched.name.as_str()
            }
            ImportSpecifierKind::Namespace => {
                let (&property, raw_tail) = path.split_first()?;
                if raw_tail != ["raw"] || !matched.category.supports_raw() {
                    return None;
                }
                if !matchers.category_accepts_name(matched.category, property) {
                    return None;
                }
                property
            }
            ImportSpecifierKind::Default => {
                return None;
            }
        };
        Some((name, matched.category))
    }

    fn resolve_declarator(
        &self,
        declarator: &'a VariableDeclarator<'a>,
        target_symbol: SymbolId,
    ) -> Option<Literal> {
        let init = declarator.init.as_ref()?;
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                if id.symbol_id.get() != Some(target_symbol) {
                    return None;
                }
                expression_to_literal(init, Some(self))
            }
            BindingPattern::ObjectPattern(_) | BindingPattern::ArrayPattern(_) => {
                // A projected object may omit a dynamic member; that does not make it null.
                if let Some(tree) = self.resolve_declarator_style_tree(declarator, target_symbol)
                    && (style_tree_has_open_value(&tree) || style_tree_has_runtime_branch(&tree))
                {
                    return None;
                }

                let source = expression_to_literal(init, Some(self))?;
                resolve_pattern_path(&declarator.id, &source, target_symbol, Some(self))
            }
            BindingPattern::AssignmentPattern(_) => None,
        }
    }

    fn resolve_declarator_style_tree(
        &self,
        declarator: &'a VariableDeclarator<'a>,
        target_symbol: SymbolId,
    ) -> Option<StyleTree> {
        let init = declarator.init.as_ref()?;
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                if id.symbol_id.get() != Some(target_symbol) {
                    return None;
                }
                expression_to_style_tree(init, Some(self))
            }
            BindingPattern::ObjectPattern(_) | BindingPattern::ArrayPattern(_) => {
                if let Some(source) = expression_to_style_tree(init, Some(self))
                    && let Some(tree) = resolve_pattern_path_style_tree(
                        &declarator.id,
                        &source,
                        target_symbol,
                        Some(self),
                    )
                {
                    return Some(tree);
                }
                // Spread-merged keys: Literal path (may become Open).
                expression_to_literal(init, Some(self))
                    .and_then(|source| {
                        resolve_pattern_path(&declarator.id, &source, target_symbol, Some(self))
                    })
                    .map(literal_to_style_tree)
                    .or_else(|| {
                        self.default_style_tree(binding_default(&declarator.id, target_symbol)?)
                    })
            }
            BindingPattern::AssignmentPattern(_) => None,
        }
    }

    /// A binding's default is one possible value, like `value ?? default`.
    fn default_style_tree(&self, default: &Expression<'_>) -> Option<StyleTree> {
        let tree = expression_to_style_tree(default, Some(self))?;
        Some(StyleTree::OpenWithFallback {
            span: crate::span_from_oxc(default.span()),
            fallback: Box::new(tree),
        })
    }

    /// Resolve one symbol bound by a parameter against its `TSTypeLiteral`
    /// annotation. A destructured parameter binds several symbols, so the
    /// pattern is walked for the slice belonging to `target_symbol`.
    fn resolve_param(
        &self,
        param: &oxc_ast::ast::FormalParameter<'a>,
        target_symbol: SymbolId,
    ) -> Option<Literal> {
        let source = resolve_param_as_type_literal(param)?;
        match &param.pattern {
            BindingPattern::BindingIdentifier(id) => {
                if id.symbol_id.get() != Some(target_symbol) {
                    return None;
                }
                Some(source)
            }
            BindingPattern::ObjectPattern(_) | BindingPattern::ArrayPattern(_) => {
                resolve_pattern_path(&param.pattern, &source, target_symbol, Some(self))
            }
            BindingPattern::AssignmentPattern(_) => None,
        }
    }

    fn resolve_param_style_tree(
        &self,
        param: &oxc_ast::ast::FormalParameter<'a>,
        target_symbol: SymbolId,
    ) -> Option<StyleTree> {
        if let Some(value) = self.resolve_param(param, target_symbol) {
            return Some(literal_to_style_tree(value));
        }
        let default = match &param.pattern {
            BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(target_symbol) => {
                param.initializer.as_deref()?
            }
            pattern => binding_default(pattern, target_symbol)?,
        };
        self.default_style_tree(default)
    }
}

/// The default written for `target` in a binding pattern, at any depth: `{ size = 'md' }`.
fn binding_default<'b>(
    pattern: &'b BindingPattern<'b>,
    target: SymbolId,
) -> Option<&'b Expression<'b>> {
    match pattern {
        BindingPattern::BindingIdentifier(_) => None,
        BindingPattern::AssignmentPattern(assignment) => match &assignment.left {
            BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(target) => {
                Some(&assignment.right)
            }
            left => binding_default(left, target),
        },
        BindingPattern::ObjectPattern(object) => object
            .properties
            .iter()
            .find_map(|property| binding_default(&property.value, target)),
        BindingPattern::ArrayPattern(array) => array
            .elements
            .iter()
            .flatten()
            .find_map(|element| binding_default(element, target)),
    }
}

fn token_call_resolution(
    dict: &TokenDictionary,
    path: &str,
    is_var: bool,
    fallback: Option<&str>,
) -> Option<TokenCallResolution> {
    if is_var {
        let value = dict.runtime_var_str(path, fallback)?.to_owned();
        return Some(TokenCallResolution {
            value,
            ref_path: path.to_owned(),
            token_path: dict.token(path).map(|_| path.to_owned()),
            needs_css_var: true,
        });
    }

    if let Some(value) = dict.runtime_value_str(path, None) {
        return Some(TokenCallResolution {
            needs_css_var: is_css_var_value(value),
            value: value.to_owned(),
            ref_path: path.to_owned(),
            token_path: Some(path.to_owned()),
        });
    }

    if let Some((color_path, _)) = path.split_once('/')
        && dict
            .token(color_path)
            .is_some_and(|token| token.category == TokenCategory::Colors)
        && let Some(value) = dict.color_mix_str(path)
    {
        return Some(TokenCallResolution {
            value,
            ref_path: color_path.to_owned(),
            token_path: Some(path.to_owned()),
            needs_css_var: true,
        });
    }

    fallback.map(|value| TokenCallResolution {
        value: value.to_owned(),
        ref_path: path.to_owned(),
        token_path: None,
        needs_css_var: is_css_var_value(value),
    })
}

fn is_css_var_value(value: &str) -> bool {
    value.trim().starts_with("var(")
}

fn collect_layers(tree: StyleTree, layers: &mut Vec<StyleTree>) {
    match tree {
        StyleTree::Array(items) => {
            for item in items {
                collect_layers(item, layers);
            }
        }
        tree if tree.sets_nothing() => {}
        tree => layers.push(tree),
    }
}

/// Flatten a chain of static member accesses to its root identifier plus the
/// dotted property path: `css.raw` → (`css`, `["raw"]`); `p.css.raw` →
/// (`p`, `["css", "raw"]`). Shared by the raw-style-call resolver here and the
/// call-site callee resolver in `calls.rs`.
pub(crate) fn flatten_static_member_path<'a>(
    expr: &'a Expression<'_>,
) -> Option<(&'a IdentifierReference<'a>, SmallVec<[&'a str; 3]>)> {
    let mut path = SmallVec::new();
    let mut current = expr;
    loop {
        match current {
            Expression::StaticMemberExpression(member) => {
                path.push(member.property.name.as_str());
                current = &member.object;
            }
            Expression::Identifier(ident) => {
                path.reverse();
                return Some((ident, path));
            }
            _ => return None,
        }
    }
}

/// Destructuring over a [`StyleTree`] (static entries only; no spread merge).
fn resolve_pattern_path_style_tree(
    pattern: &BindingPattern<'_>,
    source: &StyleTree,
    target: SymbolId,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            if id.symbol_id.get() == Some(target) {
                Some(source.clone())
            } else {
                None
            }
        }
        BindingPattern::ObjectPattern(obj) => {
            let StyleTree::Object(style_obj) = source else {
                return None;
            };
            let mut consumed = Vec::with_capacity(obj.properties.len());
            for prop in &obj.properties {
                let key = binding_property_key(&prop.key, prop.computed, resolver)?;
                consumed.push(key.clone());
                let slice = style_obj
                    .entries
                    .iter()
                    .find(|(k, _)| k == &key)
                    .map_or(&StyleTree::Null, |(_, v)| v);
                if let Some(found) =
                    resolve_pattern_path_style_tree(&prop.value, slice, target, resolver)
                {
                    return Some(found);
                }
            }
            if let Some(rest) = &obj.rest {
                let rest_entries = style_obj
                    .entries
                    .iter()
                    .filter(|(key, _)| !consumed.iter().any(|consumed| consumed == key))
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
                let rest_source = StyleTree::Object(crate::StyleObject {
                    entries: rest_entries,
                    spreads: Vec::new(),
                });
                if let Some(found) =
                    resolve_pattern_path_style_tree(&rest.argument, &rest_source, target, resolver)
                {
                    return Some(found);
                }
            }
            None
        }
        BindingPattern::ArrayPattern(arr) => {
            let StyleTree::Array(items) = source else {
                return None;
            };
            for (i, elem) in arr.elements.iter().enumerate() {
                let Some(pat) = elem else {
                    continue;
                };
                let slice = items.get(i).unwrap_or(&StyleTree::Null);
                if let Some(found) = resolve_pattern_path_style_tree(pat, slice, target, resolver) {
                    return Some(found);
                }
            }
            if let Some(rest) = &arr.rest {
                let rest_source =
                    StyleTree::Array(items.iter().skip(arr.elements.len()).cloned().collect());
                if let Some(found) =
                    resolve_pattern_path_style_tree(&rest.argument, &rest_source, target, resolver)
                {
                    return Some(found);
                }
            }
            None
        }
        BindingPattern::AssignmentPattern(asgn) => {
            if matches!(source, StyleTree::Null) {
                let default_value = expression_to_style_tree(&asgn.right, resolver)?;
                resolve_pattern_path_style_tree(&asgn.left, &default_value, target, resolver)
            } else {
                resolve_pattern_path_style_tree(&asgn.left, source, target, resolver)
            }
        }
    }
}

/// Walk a destructuring pattern paired with its source literal until
/// `target` is found. Returns the slice of `source` that binds to it.
fn resolve_pattern_path(
    pattern: &BindingPattern<'_>,
    source: &Literal,
    target: SymbolId,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<Literal> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            if id.symbol_id.get() == Some(target) {
                Some(source.clone())
            } else {
                None
            }
        }
        BindingPattern::ObjectPattern(obj) => {
            let Literal::Object(entries) = source else {
                return None;
            };
            let mut consumed = Vec::with_capacity(obj.properties.len());
            for prop in &obj.properties {
                let key = binding_property_key(&prop.key, prop.computed, resolver)?;
                consumed.push(key.clone());
                let slice = entries
                    .iter()
                    .find(|(k, _)| k == &key)
                    .map_or(&Literal::Null, |(_, v)| v);
                if let Some(found) = resolve_pattern_path(&prop.value, slice, target, resolver) {
                    return Some(found);
                }
            }
            if let Some(rest) = &obj.rest {
                let rest_entries = entries
                    .iter()
                    .filter(|(key, _)| !consumed.iter().any(|consumed| consumed == key))
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
                let rest_source = Literal::Object(rest_entries);
                if let Some(found) =
                    resolve_pattern_path(&rest.argument, &rest_source, target, resolver)
                {
                    return Some(found);
                }
            }
            None
        }
        BindingPattern::ArrayPattern(arr) => {
            let Literal::Array(items) = source else {
                return None;
            };
            for (i, elem) in arr.elements.iter().enumerate() {
                let Some(pat) = elem else {
                    continue;
                };
                let slice = items.get(i).unwrap_or(&Literal::Null);
                if let Some(found) = resolve_pattern_path(pat, slice, target, resolver) {
                    return Some(found);
                }
            }
            if let Some(rest) = &arr.rest {
                let rest_source =
                    Literal::Array(items.iter().skip(arr.elements.len()).cloned().collect());
                if let Some(found) =
                    resolve_pattern_path(&rest.argument, &rest_source, target, resolver)
                {
                    return Some(found);
                }
            }
            None
        }
        BindingPattern::AssignmentPattern(asgn) => {
            // `{ x = 'red' } = src`: missing (Null) → fold the default and
            // recurse with that. The default itself resolves without a
            // Resolver, so identifier defaults don't chain — same limitation
            // as the JS extractor outside its main scope walker.
            if matches!(source, Literal::Null) {
                let default_value = expression_to_literal(&asgn.right, resolver)?;
                resolve_pattern_path(&asgn.left, &default_value, target, resolver)
            } else {
                resolve_pattern_path(&asgn.left, source, target, resolver)
            }
        }
    }
}

fn is_component_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
}

pub(crate) fn binding_property_key(
    key: &PropertyKey<'_>,
    computed: bool,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<String> {
    if !computed {
        return match key {
            PropertyKey::StaticIdentifier(id) => Some(id.name.to_string()),
            PropertyKey::StringLiteral(s) => Some(s.value.to_string()),
            PropertyKey::NumericLiteral(n) => Some(n.value.to_string()),
            _ => None,
        };
    }
    let expr = key.as_expression()?;
    match expression_to_literal(expr, resolver)? {
        Literal::String(value) | Literal::Token { value, .. } => Some(value),
        Literal::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

/// Synthesize a `Literal::Object` from a TS enum's member initializers.
/// Auto-incremented members (no initializer) drop — matches the JS extractor.
fn resolve_enum_as_object(decl: &oxc_ast::ast::TSEnumDeclaration<'_>) -> Literal {
    let mut entries: Vec<(String, Literal)> = Vec::with_capacity(decl.body.members.len());
    for member in &decl.body.members {
        let name = match &member.id {
            oxc_ast::ast::TSEnumMemberName::Identifier(id) => id.name.to_string(),
            oxc_ast::ast::TSEnumMemberName::String(s) => s.value.to_string(),
            _ => continue,
        };
        let Some(init) = member.initializer.as_ref() else {
            continue;
        };
        // No Resolver here — sufficient for the common string/numeric case.
        if let Some(value) = expression_to_literal(init, None) {
            entries.push((name, value));
        }
    }
    Literal::Object(entries)
}

/// Fold a parameter's `TSTypeLiteral` annotation into a synthetic object
/// so `function f(x: { color: 'red' })` lets `x.color` resolve.
///
/// All-or-nothing: a member that doesn't fold to a literal makes the whole
/// annotation unresolvable. A partial object would answer `undefined` for keys
/// the type says nothing about, silently dropping the caller's real value.
fn resolve_param_as_type_literal(param: &oxc_ast::ast::FormalParameter<'_>) -> Option<Literal> {
    let annotation = param.type_annotation.as_ref()?;
    let oxc_ast::ast::TSType::TSTypeLiteral(type_lit) = &annotation.type_annotation else {
        return None;
    };
    let mut entries: Vec<(String, Literal)> = Vec::with_capacity(type_lit.members.len());
    for member in &type_lit.members {
        let oxc_ast::ast::TSSignature::TSPropertySignature(prop) = member else {
            return None;
        };
        // `{ color?: 'red' }` may be absent at runtime, so the literal type
        // isn't a value.
        if prop.optional {
            return None;
        }
        let key = match &prop.key {
            PropertyKey::StaticIdentifier(id) => id.name.to_string(),
            PropertyKey::StringLiteral(s) => s.value.to_string(),
            _ => return None,
        };
        let ann = prop.type_annotation.as_ref()?;
        entries.push((key, ts_type_to_literal(&ann.type_annotation)?));
    }
    Some(Literal::Object(entries))
}

/// Convert a TS type node to a `Literal` when it's a static literal type
/// (`'red'`, `4`, `true`). Unions, references, generics drop.
fn ts_type_to_literal(ts_type: &oxc_ast::ast::TSType<'_>) -> Option<Literal> {
    let oxc_ast::ast::TSType::TSLiteralType(lit_type) = ts_type else {
        return None;
    };
    match &lit_type.literal {
        oxc_ast::ast::TSLiteral::StringLiteral(s) => Some(Literal::String(s.value.to_string())),
        oxc_ast::ast::TSLiteral::NumericLiteral(n) => Some(Literal::Number(n.value)),
        oxc_ast::ast::TSLiteral::BooleanLiteral(b) => Some(Literal::Bool(b.value)),
        _ => None,
    }
}
