//! Extract Panda function-call usages (`css({…})`, `cva({…})`, `p.css({…})`,
//! pattern/recipe calls). Style args build a [`StyleTree`] first; encode
//! [`Literal`] `data` comes from [`project_literal`].

use crate::{
    Diagnostic, ExtractorConfig, ImportSpecifierKind, Literal, MatchCategory, MatchedImport, Span,
    StyleTree, TokenRef, dynamic_values,
    extract::VerboseFacts,
    matcher::member_display,
    runtime_literals::runtime_literals,
    scope::flatten_static_member_path,
    source_refs::{StyleSourceOwner, StyleSourceOwnerKind, collect_object_source_refs},
    span_from_oxc,
    style_blocks::collect_object_blocks,
    style_tree::{ProjectionRetention, expression_to_style_tree, project_style_args},
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use pandacss_shared::CssFactory;
use rustc_hash::FxHashSet;
use serde::Serialize;
use std::borrow::Cow;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CallCalleeKind {
    #[default]
    Direct,
    StaticMember,
}

/// Argument layout of a styled factory call, derived from its Oxc callee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsxFactoryCallKind {
    /// `styled(tag, styles, options)`.
    Direct,
    /// `styled.div(styles, options)`.
    Member,
}

impl JsxFactoryCallKind {
    /// Position of the style object or recipe argument.
    #[must_use]
    pub const fn style_arg_index(self) -> usize {
        match self {
            Self::Direct => 1,
            Self::Member => 0,
        }
    }

    /// Position of the factory options argument.
    #[must_use]
    pub const fn options_arg_index(self) -> usize {
        self.style_arg_index() + 1
    }
}

/// Oxc-derived source facts consumed by the project transformer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallFacts {
    pub callee_kind: CallCalleeKind,
    pub callee_span: Span,
    pub object_literal_context: crate::ObjectLiteralContext,
    pub raw: bool,
    /// One entry per argument; `true` only for a direct empty object literal.
    pub direct_empty_object_args: Vec<bool>,
    pub args: Vec<Option<crate::ExpressionFacts>>,
}

impl Default for CallFacts {
    fn default() -> Self {
        Self {
            callee_kind: CallCalleeKind::default(),
            callee_span: Span { start: 0, end: 0 },
            object_literal_context: crate::ObjectLiteralContext::default(),
            raw: false,
            direct_empty_object_args: Vec::new(),
            args: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedCall {
    pub category: MatchCategory,
    /// Canonical Panda name (`"css"`, `"cardStyle"`). For namespace
    /// callees (`p.css(...)`) this is the property name.
    pub name: String,
    /// Local binding at the call site — differs from `name` when the
    /// import was aliased (`import { css as nCss }`).
    pub alias: String,
    /// One entry per source argument, in order. `None` means present but
    /// not foldable (identifier, dynamic expression). A call drops only
    /// when every argument is `None`.
    pub data: Vec<Option<Literal>>,
    /// Internal-only hint for JSX factory calls such as
    /// `styled("button", button, { defaultProps })` or
    /// `styled("button", recipes.button, { defaultProps })`, where the second
    /// argument is intentionally non-literal but still names a config recipe.
    #[serde(skip)]
    pub jsx_recipe_ident: Option<String>,
    /// Styled factory argument layout; ignored for other call categories.
    #[serde(skip)]
    pub jsx_factory_kind: JsxFactoryCallKind,
    pub span: Span,
    /// Source span of each argument, from the AST — lets the transform locate an
    /// argument to rewrite without re-scanning the call for commas/parens.
    #[serde(skip)]
    pub arg_spans: Vec<Span>,
    /// Transform-facing IR (span-backed conditionals). Skipped from serde/NAPI.
    #[serde(skip)]
    pub style_args: Vec<Option<StyleTree>>,
    /// Original Oxc call shape. Skipped from serde/NAPI.
    #[serde(skip)]
    pub facts: CallFacts,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedCallsResult {
    pub calls: Vec<ExtractedCall>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Extract every Panda call site's literal arguments. Handles direct
/// identifier callees (`css({...})`) and namespace member callees
/// (`p.css({...})`).
///
/// Parse-error contract: see [`crate::extract`] — `diagnostics` is
/// authoritative; `calls` may be partial when Oxc recovers.
#[must_use]
pub fn extract_calls(
    source: &str,
    path: &str,
    matched: &[MatchedImport],
    config: &ExtractorConfig,
) -> ExtractedCallsResult {
    let allocator = Allocator::default();
    let adapted = crate::adapter::AdaptedSource::new(source, path);
    let source = adapted.code.as_ref();
    let parser_return = Parser::new(&allocator, source, adapted.source_type(path))
        .with_options(adapted.parse_options())
        .parse();

    let cross_file = config
        .cross_file
        .as_ref()
        .map(crate::CrossFileResolver::session);
    let cross_file_context = cross_file
        .as_ref()
        .map(crate::cross_file::CrossFileContext::new);
    let resolver = crate::Resolver::build(crate::scope::ResolverBuildInput {
        program: &parser_return.program,
        matched,
        matchers: Some(&config.matchers),
        tokens: config.token_dictionary.as_deref(),
        prefix: config.class_name_prefix.as_str(),
        cross_file: cross_file_context.as_ref(),
        source_path: Some(std::path::PathBuf::from(path)),
        line_index: None,
        pattern_raw_transform: None,
        recipe_raw_resolve: None,
    });
    let ctx = crate::VisitorContext::new(matched, config).with_resolver(&resolver);
    let line_index = crate::LineIndex::new(source);
    let (calls, diagnostics) = collect_calls_inner(&parser_return.program, &ctx, Some(&line_index));
    let mut diagnostics = diagnostics;
    diagnostics.extend(adapted.parse_diagnostics(&parser_return.errors));
    ExtractedCallsResult { calls, diagnostics }
}

fn collect_calls_inner(
    program: &oxc_ast::ast::Program<'_>,
    ctx: &crate::VisitorContext<'_, '_>,
    line_index: Option<&crate::LineIndex<'_>>,
) -> (Vec<ExtractedCall>, Vec<Diagnostic>) {
    let mut out = Vec::new();
    let mut diagnostics = Vec::new();
    let mut extractor = Extractor {
        ctx,
        out: &mut out,
        diagnostics: &mut diagnostics,
        line_index,
        token_refs: None,
        verbose: None,
        retain_transform_facts: true,
    };
    extractor.visit_program(program);
    (out, diagnostics)
}

pub(crate) fn collect_calls_with_token_refs(
    program: &oxc_ast::ast::Program<'_>,
    ctx: &crate::VisitorContext<'_, '_>,
    line_index: &crate::LineIndex<'_>,
    retain_transform_facts: bool,
) -> (Vec<ExtractedCall>, Vec<Diagnostic>, Vec<TokenRef>) {
    let mut calls = Vec::new();
    let mut diagnostics = Vec::new();
    let mut token_refs = Vec::new();
    let mut extractor = Extractor {
        ctx,
        out: &mut calls,
        diagnostics: &mut diagnostics,
        line_index: Some(line_index),
        token_refs: Some(&mut token_refs),
        verbose: None,
        retain_transform_facts,
    };
    extractor.visit_program(program);
    (calls, diagnostics, token_refs)
}

pub(crate) fn collect_calls_verbose(
    program: &oxc_ast::ast::Program<'_>,
    ctx: &crate::VisitorContext<'_, '_>,
    line_index: &crate::LineIndex<'_>,
) -> (
    Vec<ExtractedCall>,
    Vec<Diagnostic>,
    Vec<TokenRef>,
    VerboseFacts,
) {
    let mut calls = Vec::new();
    let mut diagnostics = Vec::new();
    let mut token_refs = Vec::new();
    let mut verbose = VerboseFacts::default();
    let mut extractor = Extractor {
        ctx,
        out: &mut calls,
        diagnostics: &mut diagnostics,
        line_index: Some(line_index),
        token_refs: Some(&mut token_refs),
        verbose: Some(&mut verbose),
        retain_transform_facts: false,
    };
    extractor.visit_program(program);
    (calls, diagnostics, token_refs, verbose)
}

struct Extractor<'walk, 'ctx, 'cb> {
    ctx: &'walk crate::VisitorContext<'ctx, 'cb>,
    out: &'walk mut Vec<ExtractedCall>,
    diagnostics: &'walk mut Vec<Diagnostic>,
    line_index: Option<&'walk crate::LineIndex<'walk>>,
    token_refs: Option<&'walk mut Vec<TokenRef>>,
    verbose: Option<&'walk mut VerboseFacts>,
    retain_transform_facts: bool,
}

/// `name` borrows from either the matched import or the AST so we don't
/// allocate per call site; only clone when committing a record.
struct ResolvedCallee<'a> {
    category: MatchCategory,
    name: Cow<'a, str>,
    alias: &'a str,
    raw: bool,
    jsx_factory_kind: JsxFactoryCallKind,
}

impl Extractor<'_, '_, '_> {
    fn resolve_callee<'a>(&'a self, call: &'a CallExpression<'_>) -> Option<ResolvedCallee<'a>> {
        self.resolve_callee_expr(&call.callee)
    }

    fn resolve_callee_expr<'a>(&'a self, callee: &'a Expression<'_>) -> Option<ResolvedCallee<'a>> {
        match callee {
            Expression::Identifier(ident) => {
                let matched = self.ctx.aliases.get(ident.name.as_str())?;
                if matched.category == MatchCategory::Jsx && !self.ctx.config.has_jsx_framework {
                    return None;
                }
                // `p({...})` where `p` is a namespace alias isn't a Panda call.
                if matched.kind == ImportSpecifierKind::Namespace {
                    return None;
                }
                // Skip a local shadowing the import (`function f(css) { css({}) }`).
                // Staged testing entrypoints have no resolver, so they fall
                // back to name-based matching.
                if let Some(resolver) = self.ctx.resolver
                    && !resolver.is_import_binding(ident)
                {
                    return None;
                }
                Some(ResolvedCallee {
                    category: matched.category,
                    name: Cow::Borrowed(&matched.name),
                    alias: &matched.alias,
                    raw: false,
                    jsx_factory_kind: JsxFactoryCallKind::Direct,
                })
            }
            Expression::StaticMemberExpression(_) => {
                let (object, path) = flatten_static_member_path(callee)?;
                let matched = self.ctx.aliases.get(object.name.as_str())?;
                if matched.category == MatchCategory::Jsx && !self.ctx.config.has_jsx_framework {
                    return None;
                }
                if let Some(resolver) = self.ctx.resolver
                    && !resolver.is_import_binding(object)
                {
                    return None;
                }

                if matched.kind == ImportSpecifierKind::Named {
                    if matched.category == MatchCategory::Jsx
                        && self.ctx.config.matchers.is_jsx_factory(&matched.name)
                    {
                        return Some(ResolvedCallee {
                            category: matched.category,
                            name: Cow::Owned(member_display(&matched.name, &path)),
                            alias: &matched.alias,
                            raw: false,
                            jsx_factory_kind: JsxFactoryCallKind::Member,
                        });
                    }
                    if path.as_slice() != ["raw"] || !matched.category.supports_raw() {
                        return None;
                    }
                    return Some(ResolvedCallee {
                        category: matched.category,
                        name: Cow::Borrowed(&matched.name),
                        alias: &matched.alias,
                        raw: true,
                        jsx_factory_kind: JsxFactoryCallKind::Direct,
                    });
                }

                if matched.kind != ImportSpecifierKind::Namespace {
                    return None;
                }
                let (&property, raw_tail) = path.split_first()?;
                if !raw_tail.is_empty() && raw_tail != ["raw"] {
                    return None;
                }
                if raw_tail == ["raw"] && !matched.category.supports_raw() {
                    return None;
                }
                if !self
                    .ctx
                    .config
                    .matchers
                    .category_accepts_name(matched.category, property)
                {
                    return None;
                }

                Some(ResolvedCallee {
                    category: matched.category,
                    name: Cow::Borrowed(property),
                    alias: &matched.alias,
                    raw: raw_tail == ["raw"],
                    jsx_factory_kind: JsxFactoryCallKind::Direct,
                })
            }
            _ => None,
        }
    }
}

fn should_emit_call(
    category: MatchCategory,
    data: &[Option<Literal>],
    jsx_recipe_ident: Option<&str>,
) -> bool {
    if category == MatchCategory::Jsx {
        return jsx_recipe_ident.is_some()
            || data
                .iter()
                .flatten()
                .any(|literal| matches!(literal, Literal::Object(_)));
    }
    if matches!(category, MatchCategory::Recipe | MatchCategory::Pattern) {
        // A config-recipe/pattern call always renders base + default styles,
        // even with a missing or dynamic arg (destructures to "no selection"
        // at runtime) — so it always emits.
        return true;
    }
    data.iter().any(Option::is_some)
}

fn dynamic_style_value_diagnostic(
    category: MatchCategory,
    name: &str,
    span: Span,
    line_index: Option<&crate::LineIndex<'_>>,
) -> Diagnostic {
    let mut diagnostic = Diagnostic::warning(
        crate::diagnostic_codes::PANDA_CALL_UNEXTRACTABLE,
        format!(
            "{category:?} call `{name}` received a dynamic argument, so no static CSS was generated for this call"
        ),
    );
    diagnostic.span = Some(span);
    if let Some(line_index) = line_index {
        diagnostic.location = Some(line_index.locate_range(span.start, span.end));
    }
    diagnostic
}

impl Extractor<'_, '_, '_> {
    fn collect_dynamic_values(
        &mut self,
        category: MatchCategory,
        raw: bool,
        call: &CallExpression<'_>,
        style_args: &[Option<StyleTree>],
    ) {
        let mut forwarded = Vec::new();
        if self.verbose.is_some()
            && category == MatchCategory::Css
            && let Some(resolver) =
                dynamic_values::forwarding_resolver(self.ctx.config, self.ctx.resolver)
        {
            for argument in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
                dynamic_values::collect_forwarded_css_props(argument, resolver, &mut forwarded);
            }
        }
        if let Some(verbose) = self.verbose.as_deref_mut() {
            let reported_before = verbose.dynamic_style_values.len();
            dynamic_values::collect_call(
                category,
                &call.arguments,
                style_args,
                &forwarded,
                &mut verbose.dynamic_style_values,
            );
            let reports_own_values = verbose.dynamic_style_values.len() > reported_before;
            // A pattern only folds into the enclosing style when its props are static.
            let folds = category != MatchCategory::Pattern
                || style_args
                    .iter()
                    .all(|tree| tree.as_ref().is_some_and(StyleTree::is_static));
            if raw && (folds || reports_own_values) {
                verbose.raw_call_spans.push(span_from_oxc(call.span));
            }
        }
    }
}

impl<'a> Visit<'a> for Extractor<'_, '_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let (Some(resolver), Some(token_refs)) =
            (self.ctx.resolver, self.token_refs.as_deref_mut())
        {
            if let Some(path) = resolver.resolved_token_call_path(call) {
                token_refs.push(TokenRef {
                    path,
                    span: span_from_oxc(call.span),
                    needs_css_var: resolver.token_call_needs_css_var(call),
                    is_var: resolver.token_call_is_var(call),
                    value: resolver.token_call_value(call),
                });
            } else if let Some(path) = resolver.token_call_path(call) {
                token_refs.push(TokenRef {
                    path,
                    span: span_from_oxc(call.span),
                    needs_css_var: resolver.token_call_needs_css_var(call),
                    is_var: resolver.token_call_is_var(call),
                    value: resolver.token_call_value(call),
                });
            }
        }

        // Records the fold so the transform can pin the styles at this site.
        if let Some(resolver) = self.ctx.resolver {
            self.resolve_imported_raw(resolver, call);
            resolver.resolve_imported_recipe_call(call);
        }

        if let Some(resolved) = self.resolve_callee(call) {
            let resolver = self.ctx.resolver;
            let category = resolved.category;
            let raw = resolved.raw;
            let name = resolved.name.into_owned();
            let alias = resolved.alias.to_owned();
            let jsx_factory_kind = resolved.jsx_factory_kind;
            let jsx_recipe_ident = (category == MatchCategory::Jsx)
                .then(|| self.jsx_recipe_identifier(call, jsx_factory_kind))
                .flatten();

            let style_args: Vec<Option<StyleTree>> = call
                .arguments
                .iter()
                .map(|arg| argument_to_style_tree(arg, resolver))
                .collect();
            self.collect_dynamic_values(category, raw, call, &style_args);
            let retain = self.retain_transform_facts;
            let retention = if retain {
                ProjectionRetention::Retain
            } else {
                ProjectionRetention::Discard
            };
            let (data, style_args) =
                self.project_call_args(category, &name, call, style_args, retention);
            let arg_spans = if retain {
                call.arguments
                    .iter()
                    .map(|arg| span_from_oxc(arg.span()))
                    .collect()
            } else {
                Vec::new()
            };

            if should_emit_call(category, &data, jsx_recipe_ident.as_deref()) {
                if let Some(verbose) = self.verbose.as_deref_mut() {
                    let owner = StyleSourceOwner {
                        kind: StyleSourceOwnerKind::Call,
                        index: u32::try_from(self.out.len()).unwrap_or(u32::MAX),
                        span: span_from_oxc(call.span),
                    };
                    collect_call_source_facts(call, self.ctx.resolver, owner, verbose);
                }
                self.out.push(ExtractedCall {
                    jsx_factory_kind,
                    category,
                    name,
                    alias,
                    data,
                    jsx_recipe_ident,
                    span: span_from_oxc(call.span),
                    arg_spans,
                    style_args,
                    facts: if retain {
                        call_facts(call, raw, resolver)
                    } else {
                        CallFacts::default()
                    },
                });
            } else if category != MatchCategory::Jsx
                && !data.is_empty()
                && !self.ctx.config.has_jsx_framework
            {
                self.diagnostics.push(dynamic_style_value_diagnostic(
                    category,
                    &name,
                    span_from_oxc(call.span),
                    self.line_index,
                ));
            }
        }
        walk::walk_call_expression(self, call);
    }
}

fn call_callee_kind(callee: &Expression<'_>) -> CallCalleeKind {
    if matches!(
        callee.get_inner_expression(),
        Expression::StaticMemberExpression(_)
    ) {
        CallCalleeKind::StaticMember
    } else {
        CallCalleeKind::Direct
    }
}

fn call_facts(
    call: &CallExpression<'_>,
    raw: bool,
    resolver: Option<&crate::Resolver<'_, '_>>,
) -> CallFacts {
    CallFacts {
        callee_kind: call_callee_kind(&call.callee),
        callee_span: span_from_oxc(call.callee.span()),
        object_literal_context: resolver
            .map_or(crate::ObjectLiteralContext::StatementStart, |resolver| {
                crate::transform_facts::object_literal_context(call, resolver.semantic())
            }),
        raw,
        direct_empty_object_args: call
            .arguments
            .iter()
            .map(|arg| {
                matches!(
                    arg.as_expression().map(Expression::get_inner_expression),
                    Some(Expression::ObjectExpression(object)) if object.properties.is_empty()
                )
            })
            .collect(),
        args: call
            .arguments
            .iter()
            .map(|arg| {
                arg.as_expression()
                    .map(crate::transform_facts::expression_facts)
            })
            .collect(),
    }
}

fn collect_call_source_facts(
    call: &CallExpression<'_>,
    resolver: Option<&crate::Resolver<'_, '_>>,
    owner: StyleSourceOwner,
    verbose: &mut VerboseFacts,
) {
    for arg in &call.arguments {
        let Some(Expression::ObjectExpression(obj)) = arg.as_expression() else {
            continue;
        };

        collect_object_source_refs(
            obj,
            resolver,
            owner,
            &mut Vec::new(),
            &mut verbose.style_source_refs,
        );
        collect_object_blocks(
            obj,
            resolver,
            owner,
            &mut Vec::new(),
            &mut verbose.style_blocks,
        );
    }
}

impl Extractor<'_, '_, '_> {
    fn mark_resolved_call(&mut self, call: &CallExpression<'_>) {
        if let Some(verbose) = self.verbose.as_deref_mut() {
            verbose.raw_call_spans.push(span_from_oxc(call.span));
        }
    }

    fn resolve_imported_raw(
        &mut self,
        resolver: &crate::Resolver<'_, '_>,
        call: &CallExpression<'_>,
    ) {
        resolver.resolve_imported_recipe_raw_call(call);
        if resolver
            .resolve_conditional_imported_raw_style_tree(call)
            .is_some()
        {
            self.mark_resolved_call(call);
        }
    }

    fn project_call_args(
        &mut self,
        category: MatchCategory,
        name: &str,
        call: &CallExpression<'_>,
        style_args: Vec<Option<StyleTree>>,
        retention: ProjectionRetention,
    ) -> (Vec<Option<Literal>>, Vec<Option<StyleTree>>) {
        let is_factory = category == MatchCategory::Css && CssFactory::from_name(name).is_some();
        let conditional_arg = match style_args.first() {
            Some(Some(tree)) if is_factory && !tree.is_static() => Some(tree),
            _ => None,
        };
        let Some(tree) = conditional_arg else {
            return project_style_args(style_args, retention);
        };
        let source = self.ctx.resolver.map(crate::Resolver::source_text);
        let values = Literal::from_alternatives(runtime_literals(tree, source));
        if values.is_some() {
            self.mark_resolved_call(call);
        }
        let (mut data, style_args) = project_style_args(style_args, retention);
        data[0] = values;
        (data, style_args)
    }

    fn jsx_recipe_identifier(
        &self,
        call: &CallExpression<'_>,
        kind: JsxFactoryCallKind,
    ) -> Option<String> {
        let arg = call
            .arguments
            .get(kind.style_arg_index())?
            .as_expression()?;
        self.recipe_name_from_expr(arg, &mut FxHashSet::default())
    }

    fn recipe_name_from_expr(
        &self,
        expr: &Expression<'_>,
        visiting: &mut FxHashSet<SymbolId>,
    ) -> Option<String> {
        let inner = expr.get_inner_expression();
        match inner {
            Expression::Identifier(ident) => self.recipe_name_from_ident(ident, visiting),
            Expression::StaticMemberExpression(_) => self.recipe_name_from_member(inner, visiting),
            _ => None,
        }
    }

    fn recipe_name_from_ident(
        &self,
        ident: &IdentifierReference<'_>,
        visiting: &mut FxHashSet<SymbolId>,
    ) -> Option<String> {
        if self.is_import_like(ident) {
            return self.named_recipe_import_name(ident);
        }
        let resolver = self.ctx.resolver?;
        let symbol_id = resolver.symbol_for_identifier(ident)?;
        if !visiting.insert(symbol_id) {
            return None;
        }
        let init = resolver.unmutated_binding_init(symbol_id)?;
        self.recipe_name_from_expr(init, visiting)
    }

    fn recipe_name_from_member(
        &self,
        expr: &Expression<'_>,
        visiting: &mut FxHashSet<SymbolId>,
    ) -> Option<String> {
        let (object, path) = flatten_static_member_path(expr)?;
        let [property] = path.as_slice() else {
            return None;
        };
        self.recipe_namespace_root(object, visiting)?;
        self.ctx
            .config
            .matchers
            .category_accepts_name(MatchCategory::Recipe, property)
            .then(|| (*property).to_owned())
    }

    fn recipe_namespace_root(
        &self,
        ident: &IdentifierReference<'_>,
        visiting: &mut FxHashSet<SymbolId>,
    ) -> Option<&MatchedImport> {
        if self.is_import_like(ident) {
            return self.namespace_recipe_import(ident);
        }
        let resolver = self.ctx.resolver?;
        let symbol_id = resolver.symbol_for_identifier(ident)?;
        if !visiting.insert(symbol_id) {
            return None;
        }
        let init = resolver.unmutated_binding_init(symbol_id)?;
        match init.get_inner_expression() {
            Expression::Identifier(inner) => self.recipe_namespace_root(inner, visiting),
            _ => None,
        }
    }

    fn is_import_like(&self, ident: &IdentifierReference<'_>) -> bool {
        self.ctx
            .resolver
            .is_none_or(|resolver| resolver.is_import_binding(ident))
    }

    fn named_recipe_import_name(&self, ident: &IdentifierReference<'_>) -> Option<String> {
        let matched = self.ctx.aliases.get(ident.name.as_str())?;
        (matched.kind == ImportSpecifierKind::Named && matched.category == MatchCategory::Recipe)
            .then(|| matched.name.clone())
    }

    fn namespace_recipe_import(&self, ident: &IdentifierReference<'_>) -> Option<&MatchedImport> {
        let matched = self.ctx.aliases.get(ident.name.as_str())?;
        (matched.kind == ImportSpecifierKind::Namespace
            && matched.category == MatchCategory::Recipe)
            .then_some(matched)
    }
}

fn argument_to_style_tree(
    arg: &Argument<'_>,
    resolver: Option<&crate::Resolver<'_, '_>>,
) -> Option<StyleTree> {
    arg.as_expression()
        .and_then(|e| expression_to_style_tree(e, resolver))
}
