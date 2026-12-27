//! Extract JSX style-prop usages (`<Box mt="4" />`, `<styled.div color="red" />`,
//! `<JSX.Stack>`) into a single style object per element, merging literal
//! `{...spread}` attributes in source order.

use crate::{
    Diagnostic, ExpressionFacts, ExtractorConfig, ImportSpecifierKind, JsxKind, JsxTagAction,
    Literal, MatchCategory, MatchedImport, Matchers, Span, StyleObject, StyleTree, VisitorContext,
    dynamic_values,
    extract::VerboseFacts,
    jsx_react_runtime,
    matcher::{is_css_prop_name, member_display},
    source_refs::{StyleSourceOwner, StyleSourceOwnerKind, collect_jsx_attribute_source_refs},
    span_from_oxc,
    style_blocks::collect_jsx_blocks,
    style_tree::{
        ProjectionRetention, jsx_attributes_to_style_tree, project_style, retain_style_tree_props,
    },
    styled_bindings::{StyledBinding, StyledBindings, collect_styled_bindings},
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierReference, JSXAttributeItem, JSXAttributeName,
    JSXAttributeValue, JSXElement, JSXElementName, JSXMemberExpression, JSXMemberExpressionObject,
    JSXOpeningElement, Program, StaticMemberExpression,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;
use serde::Serialize;
use smallvec::SmallVec;
use std::borrow::Cow;

/// Classify a resolved JSX tag. Factories win (matched against the local
/// `alias` or canonical `name`); pattern/recipe names come from
/// `jsx_kinds`; anything else is a plain component.
pub(crate) fn jsx_kind(matchers: &Matchers, name: &str, alias: &str) -> JsxKind {
    // The factory is the leading segment of `name`, e.g. `styled` in `styled.div`.
    let leading = name.split('.').next().unwrap_or(name);
    if matchers.is_jsx_factory(alias) || matchers.is_jsx_factory(leading) {
        return JsxKind::Factory;
    }
    matchers
        .jsx_kinds
        .get(name)
        .copied()
        .unwrap_or(JsxKind::Component)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedJsx {
    pub category: MatchCategory,
    /// Fine-grained classification (factory / pattern / recipe / component)
    /// so consumers don't re-derive it from config.
    pub kind: JsxKind,
    /// Canonical name. `<styled.div>` → `"styled.div"`;
    /// `<JSX.Stack>` (namespace) → `"Stack"`.
    pub name: String,
    /// Local root binding (`"styled"` for `<styled.div>`, `"JSX"` for
    /// `<JSX.Stack>`).
    pub alias: String,
    /// Prop/value map; non-literal values are skipped and literal spreads
    /// merge in source order. Empty for a matched element with no
    /// extractable props — the element itself is the signal.
    pub data: Literal,
    pub span: Span,
    /// `</Name>` span from the AST; `None` when self-closing. Lets the transform
    /// edit the exact closing tag instead of text-searching for it.
    #[serde(skip)]
    pub closing_span: Option<Span>,
    /// Per-attribute spans/kinds from the AST, so the transform reconstructs the
    /// opening tag from exact boundaries instead of re-scanning source text.
    #[serde(skip)]
    pub attributes: Vec<JsxAttr>,
    /// Tag resolved via a matched Panda import (importMap-aware): the transform
    /// may rewrite it. `false` for name-only matches — extracted for CSS, but the
    /// JSX is left untouched.
    #[serde(skip)]
    pub panda_owned: bool,
    /// Transform-facing IR (span-backed conditionals). Skipped from serde/NAPI.
    #[serde(skip)]
    pub style: Option<StyleTree>,
    /// Original Oxc site shape. Skipped from serde/NAPI.
    #[serde(skip)]
    pub source: JsxSourceFacts,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum JsxSourceKind {
    #[default]
    Element,
    RuntimeCall,
    FrameworkTemplate,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JsxSourceFacts {
    pub kind: JsxSourceKind,
    pub callee_span: Option<Span>,
    pub args: Vec<ExpressionFacts>,
    pub factory_intrinsic: Option<String>,
    pub styled_base: bool,
    /// Oxc span of `JSXOpeningElement::name` (e.g. `Button`, `Tabs.Root`).
    pub tag_name_span: Option<Span>,
    /// Oxc span of `JSXOpeningElement::type_arguments` (e.g. `<Item, string>`).
    pub type_arguments_span: Option<Span>,
}

/// One opening-element attribute located from the AST.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JsxAttr {
    /// `None` for `{...spread}`.
    pub name: Option<String>,
    pub span: Span,
    pub spread: bool,
    /// Value is an expression container (`={…}`) or JSX, not a string literal.
    pub dynamic: bool,
    /// Oxc-cooked static string value.
    #[serde(skip)]
    pub static_value: Option<String>,
    /// Oxc expression facts for an expression-container value.
    #[serde(skip)]
    pub value: Option<ExpressionFacts>,
    /// Oxc expression facts for `{...spread}`.
    #[serde(skip)]
    pub spread_argument: Option<ExpressionFacts>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedJsxResult {
    pub jsx: Vec<ExtractedJsx>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Find every Panda JSX element and extract its attributes. Handles
/// direct named tags (`<Box>`), styled factories (`<styled.div>`), and
/// namespace chains (`<JSX.styled.div>`, `<JSX.Stack>`).
///
/// Parse-error contract: see [`crate::extract`] — `diagnostics` is
/// authoritative; `jsx` may be partial when Oxc recovers.
#[must_use]
pub fn extract_jsx(
    source: &str,
    path: &str,
    matched: &[MatchedImport],
    config: &ExtractorConfig,
) -> ExtractedJsxResult {
    if !config.has_jsx_framework {
        return ExtractedJsxResult::default();
    }

    let allocator = Allocator::default();
    let raw_source = source;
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
    let imports = if config.jsx.tag_rules_use_from() {
        crate::imports::collect_imports(&parser_return.program)
    } else {
        Vec::new()
    };
    let ctx = VisitorContext::new(matched, config)
        .with_resolver(&resolver)
        .with_imports(&imports);
    let mut jsx = collect_jsx(&parser_return.program, &ctx, true);
    jsx.extend(crate::template_styles::collect_template_styles(
        raw_source,
        &adapted,
        path,
        matched,
        config,
        &parser_return.program,
        &resolver,
        true,
        None,
        0,
    ));
    ExtractedJsxResult {
        jsx,
        diagnostics: adapted.parse_diagnostics(&parser_return.errors),
    }
}

pub(crate) fn collect_jsx(
    program: &Program<'_>,
    ctx: &VisitorContext<'_, '_>,
    retain_transform_facts: bool,
) -> Vec<ExtractedJsx> {
    let mut out = Vec::new();
    let react_runtime = jsx_react_runtime::ReactRuntimeImports::from_program(program);
    let mut extractor = Extractor {
        ctx,
        out: &mut out,
        react_runtime,
        verbose: None,
        styled_bindings: collect_styled_bindings(program, ctx),
        retain_transform_facts,
    };
    extractor.visit_program(program);
    out
}

pub(crate) fn collect_jsx_verbose(
    program: &Program<'_>,
    ctx: &VisitorContext<'_, '_>,
) -> (Vec<ExtractedJsx>, VerboseFacts) {
    let mut out = Vec::new();
    let mut verbose = VerboseFacts::default();
    let react_runtime = jsx_react_runtime::ReactRuntimeImports::from_program(program);
    let mut extractor = Extractor {
        ctx,
        out: &mut out,
        react_runtime,
        verbose: Some(&mut verbose),
        styled_bindings: collect_styled_bindings(program, ctx),
        retain_transform_facts: false,
    };
    extractor.visit_program(program);
    (out, verbose)
}

fn collect_jsx_attrs(attributes: &[JSXAttributeItem<'_>]) -> Vec<JsxAttr> {
    attributes
        .iter()
        .map(|item| match item {
            JSXAttributeItem::SpreadAttribute(spread) => JsxAttr {
                name: None,
                span: span_from_oxc(spread.span),
                spread: true,
                dynamic: true,
                static_value: None,
                value: None,
                spread_argument: Some(crate::transform_facts::expression_facts(&spread.argument)),
            },
            JSXAttributeItem::Attribute(attr) => {
                let static_value = match attr.value.as_ref() {
                    Some(JSXAttributeValue::StringLiteral(value)) => Some(value.value.to_string()),
                    Some(JSXAttributeValue::ExpressionContainer(container)) => container
                        .expression
                        .as_expression()
                        .and_then(|expression| match expression.get_inner_expression() {
                            Expression::StringLiteral(value) => Some(value.value.to_string()),
                            _ => None,
                        }),
                    _ => None,
                };
                let value = attr.value.as_ref().and_then(|value| match value {
                    JSXAttributeValue::ExpressionContainer(container) => container
                        .expression
                        .as_expression()
                        .map(crate::transform_facts::expression_facts),
                    _ => None,
                });
                JsxAttr {
                    name: Some(jsx_attribute_name(&attr.name)),
                    span: span_from_oxc(attr.span),
                    spread: false,
                    dynamic: matches!(
                        attr.value.as_ref(),
                        Some(
                            JSXAttributeValue::ExpressionContainer(_)
                                | JSXAttributeValue::Element(_)
                                | JSXAttributeValue::Fragment(_)
                        )
                    ),
                    static_value,
                    value,
                    spread_argument: None,
                }
            }
        })
        .collect()
}

fn jsx_attribute_name(name: &JSXAttributeName<'_>) -> String {
    match name {
        JSXAttributeName::Identifier(id) => id.name.to_string(),
        JSXAttributeName::NamespacedName(ns) => {
            format!("{}:{}", ns.namespace.name, ns.name.name)
        }
    }
}

pub(crate) struct Extractor<'walk, 'ctx, 'cb> {
    ctx: &'walk VisitorContext<'ctx, 'cb>,
    out: &'walk mut Vec<ExtractedJsx>,
    react_runtime: jsx_react_runtime::ReactRuntimeImports,
    verbose: Option<&'walk mut VerboseFacts>,
    styled_bindings: StyledBindings,
    pub(crate) retain_transform_facts: bool,
}

pub(crate) struct ResolvedTag<'a> {
    pub(crate) category: MatchCategory,
    pub(crate) name: Cow<'a, str>,
    pub(crate) alias: Cow<'a, str>,
    pub(crate) emit_empty: bool,
    /// `true` when resolved via a matched Panda import; `false` for the
    /// name-only `should_match_tag` fallback.
    pub(crate) panda_owned: bool,
    /// Set when the tag is a local `styled()` chain the fold may collapse to
    /// its host element.
    pub(crate) styled: Option<&'a StyledBinding>,
    /// Style props a `jsxMatchTag` rule limits this tag to.
    pub(crate) props: Option<&'a FxHashSet<String>>,
}

impl Extractor<'_, '_, '_> {
    fn resolve_tag<'a>(&'a self, name: &'a JSXElementName<'_>) -> Option<ResolvedTag<'a>> {
        let detected = self.detect_tag(name);
        if self.ctx.config.jsx.tag_rules.is_empty() {
            return detected;
        }
        let (tag, root) = match name {
            JSXElementName::IdentifierReference(id) => {
                (Cow::Borrowed(id.name.as_str()), id.name.as_str())
            }
            JSXElementName::MemberExpression(member) => {
                let (root, _, path) = flatten_member(member)?;
                (Cow::Owned(member_display(root, &path)), root)
            }
            _ => return detected,
        };
        self.apply_tag_rule(detected, tag, root)
    }

    /// `jsxMatchTag` rules sit above Panda's own detection: the last matching
    /// rule ignores the tag or includes it, whatever Panda decided.
    fn apply_tag_rule<'a>(
        &'a self,
        detected: Option<ResolvedTag<'a>>,
        tag: Cow<'a, str>,
        root: &'a str,
    ) -> Option<ResolvedTag<'a>> {
        let from = self.ctx.import_sources.get(root).copied();
        match self.ctx.config.jsx.tag_rule(&tag, from) {
            None => detected,
            Some(JsxTagAction::Ignore) => None,
            Some(JsxTagAction::Include(props)) => {
                let mut resolved = detected.unwrap_or(ResolvedTag {
                    category: MatchCategory::Jsx,
                    name: tag,
                    alias: Cow::Borrowed(root),
                    emit_empty: false,
                    panda_owned: false,
                    styled: None,
                    props: None,
                });
                resolved.props = props.as_deref();
                Some(resolved)
            }
        }
    }

    fn detect_tag<'a>(&'a self, name: &'a JSXElementName<'_>) -> Option<ResolvedTag<'a>> {
        // Lowercase HTML idents, `JSXNamespacedName` (`<svg:circle>`),
        // and `ThisExpression` (`<this.X>`) are never Panda usages.
        match name {
            JSXElementName::IdentifierReference(id) => {
                if let Some(matched) = self.ctx.aliases.get(id.name.as_str()) {
                    if matched.kind != ImportSpecifierKind::Named {
                        return None;
                    }
                    if !self
                        .ctx
                        .config
                        .matchers
                        .category_accepts_name(matched.category, &matched.name)
                    {
                        return None;
                    }
                    if let Some(resolver) = self.ctx.resolver
                        && !resolver.is_import_binding(id)
                    {
                        return None;
                    }
                    return Some(ResolvedTag {
                        category: matched.category,
                        name: Cow::Borrowed(&matched.name),
                        alias: Cow::Borrowed(&matched.alias),
                        emit_empty: true,
                        panda_owned: true,
                        styled: None,
                        props: None,
                    });
                }

                let tag_name = id.name.as_str();
                // A local `styled()` chain stands in for `<{factory}.{tag}>`, so the
                // fold reaches it with the machinery host factories already use.
                // Only when the tag resolves to the symbol we recorded — a local
                // binding may shadow the module-level chain.
                if let Some(binding) = self.styled_bindings.get(tag_name)
                    && binding.symbol_id.is_some()
                    && let Some(resolver) = self.ctx.resolver
                    && resolver.symbol_for_identifier(id) == binding.symbol_id
                {
                    return Some(ResolvedTag {
                        category: MatchCategory::Jsx,
                        name: Cow::Owned(format!("{}.{}", binding.factory, binding.intrinsic)),
                        alias: Cow::Borrowed(tag_name),
                        emit_empty: true,
                        panda_owned: true,
                        styled: Some(binding),
                        props: None,
                    });
                }

                let is_configured_component = self.ctx.config.jsx.is_component_tag(tag_name);
                if !is_configured_component
                    && !self
                        .ctx
                        .config
                        .jsx
                        .should_match_tag(tag_name, self.ctx.config.has_jsx_framework)
                {
                    return None;
                }
                Some(ResolvedTag {
                    category: MatchCategory::Jsx,
                    name: Cow::Borrowed(tag_name),
                    alias: Cow::Borrowed(tag_name),
                    emit_empty: is_configured_component,
                    panda_owned: false,
                    styled: None,
                    props: None,
                })
            }
            JSXElementName::MemberExpression(member) => {
                let (root, root_ident, path) = flatten_member(member)?;
                self.resolve_member(root, root_ident, &path)
            }
            _ => None,
        }
    }

    fn resolve_member<'a>(
        &'a self,
        root: &'a str,
        root_ident: &'a IdentifierReference<'_>,
        path: &[&str],
    ) -> Option<ResolvedTag<'a>> {
        let Some(matched) = self.ctx.aliases.get(root) else {
            let display = member_display(root, path);
            let is_configured_component = self.ctx.config.jsx.is_component_tag(&display);
            if is_configured_component
                || self
                    .ctx
                    .config
                    .jsx
                    .should_match_tag(&display, self.ctx.config.has_jsx_framework)
            {
                return Some(ResolvedTag {
                    category: MatchCategory::Jsx,
                    name: Cow::Owned(display),
                    alias: Cow::Borrowed(root),
                    emit_empty: is_configured_component,
                    panda_owned: false,
                    styled: None,
                    props: None,
                });
            }
            return None;
        };
        if let Some(resolver) = self.ctx.resolver
            && !resolver.is_import_binding(root_ident)
        {
            return None;
        }
        match matched.kind {
            ImportSpecifierKind::Named => {
                // A named member tag is a Panda usage only for a factory or a
                // recipe-configured member name.
                if self.ctx.config.matchers.is_jsx_factory(&matched.name) {
                    if !self
                        .ctx
                        .config
                        .matchers
                        .category_accepts_name(matched.category, &matched.name)
                    {
                        return None;
                    }
                    let display = member_display(&matched.name, path);
                    return Some(ResolvedTag {
                        category: matched.category,
                        name: Cow::Owned(display),
                        alias: Cow::Borrowed(&matched.alias),
                        emit_empty: true,
                        panda_owned: true,
                        styled: None,
                        props: None,
                    });
                }

                let display = member_display(&matched.name, path);
                if !self.ctx.config.jsx.is_component_tag(&display) {
                    return None;
                }
                Some(ResolvedTag {
                    category: matched.category,
                    name: Cow::Owned(display),
                    alias: Cow::Borrowed(&matched.alias),
                    emit_empty: true,
                    panda_owned: true,
                    styled: None,
                    props: None,
                })
            }
            ImportSpecifierKind::Namespace => {
                let first = path.first()?;
                if !self
                    .ctx
                    .config
                    .matchers
                    .category_accepts_name(matched.category, first)
                {
                    return None;
                }
                Some(ResolvedTag {
                    category: matched.category,
                    name: Cow::Owned(join_path(path)),
                    alias: Cow::Borrowed(&matched.alias),
                    emit_empty: true,
                    panda_owned: true,
                    styled: None,
                    props: None,
                })
            }
            ImportSpecifierKind::Default => None,
        }
    }

    pub(crate) fn resolve_runtime_tag<'a>(
        &'a self,
        expr: &'a Expression<'_>,
    ) -> Option<ResolvedTag<'a>> {
        let detected = self.detect_runtime_tag(expr);
        if self.ctx.config.jsx.tag_rules.is_empty() {
            return detected;
        }
        let (tag, root) = match expr {
            Expression::Identifier(id) => (Cow::Borrowed(id.name.as_str()), id.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                let (root, _, path) = flatten_expr_member(member)?;
                (Cow::Owned(member_display(root, &path)), root)
            }
            _ => return detected,
        };
        self.apply_tag_rule(detected, tag, root)
    }

    fn detect_runtime_tag<'a>(&'a self, expr: &'a Expression<'_>) -> Option<ResolvedTag<'a>> {
        match expr {
            Expression::Identifier(id) => {
                if let Some(matched) = self.ctx.aliases.get(id.name.as_str()) {
                    if matched.kind != ImportSpecifierKind::Named {
                        return None;
                    }
                    if let Some(resolver) = self.ctx.resolver
                        && !resolver.is_import_binding(id)
                    {
                        return None;
                    }
                    if !self
                        .ctx
                        .config
                        .matchers
                        .category_accepts_name(matched.category, &matched.name)
                    {
                        return None;
                    }
                    return Some(ResolvedTag {
                        category: matched.category,
                        name: Cow::Borrowed(&matched.name),
                        alias: Cow::Borrowed(&matched.alias),
                        emit_empty: true,
                        panda_owned: true,
                        styled: None,
                        props: None,
                    });
                }

                let tag_name = id.name.as_str();
                let is_configured_component = self.ctx.config.jsx.is_component_tag(tag_name);
                if !is_configured_component
                    && !self
                        .ctx
                        .config
                        .jsx
                        .should_match_tag(tag_name, self.ctx.config.has_jsx_framework)
                {
                    return None;
                }
                Some(ResolvedTag {
                    category: MatchCategory::Jsx,
                    name: Cow::Borrowed(tag_name),
                    alias: Cow::Borrowed(tag_name),
                    emit_empty: is_configured_component,
                    panda_owned: false,
                    styled: None,
                    props: None,
                })
            }
            Expression::StringLiteral(s) => {
                let tag_name = s.value.as_str();
                if !self.ctx.config.jsx.is_component_tag(tag_name) {
                    return None;
                }
                Some(ResolvedTag {
                    category: MatchCategory::Jsx,
                    name: Cow::Borrowed(tag_name),
                    alias: Cow::Borrowed(tag_name),
                    emit_empty: true,
                    panda_owned: false,
                    styled: None,
                    props: None,
                })
            }
            Expression::StaticMemberExpression(member) => {
                let (root, root_ident, path) = flatten_expr_member(member)?;
                self.resolve_member(root, root_ident, &path)
            }
            _ => None,
        }
    }
}

impl Extractor<'_, '_, '_> {
    fn collect_jsx_source_facts(&mut self, element: &JSXOpeningElement<'_>, tag_name: &str) {
        let Some(verbose) = self.verbose.as_deref_mut() else {
            return;
        };

        let owner = StyleSourceOwner {
            kind: StyleSourceOwnerKind::Jsx,
            index: u32::try_from(self.out.len()).unwrap_or(u32::MAX),
            span: span_from_oxc(element.span),
        };

        collect_jsx_attribute_source_refs(
            &element.attributes,
            self.ctx.resolver,
            &self.ctx.config.jsx,
            tag_name,
            owner,
            &mut verbose.style_source_refs,
        );
        collect_jsx_blocks(element, self.ctx.resolver, owner, &mut verbose.style_blocks);
    }

    /// Spans of `css={cssProp}` / `css={[base, cssProp]}` values forwarding the component's own prop.
    fn forwarded_css_attributes(&self, attributes: &[JSXAttributeItem<'_>]) -> Vec<Span> {
        let mut forwarded = Vec::new();
        let Some(resolver) =
            dynamic_values::forwarding_resolver(self.ctx.config, self.ctx.resolver)
        else {
            return forwarded;
        };
        for attribute in attributes {
            let JSXAttributeItem::Attribute(attribute) = attribute else {
                continue;
            };
            let (
                JSXAttributeName::Identifier(name),
                Some(JSXAttributeValue::ExpressionContainer(value)),
            ) = (&attribute.name, &attribute.value)
            else {
                continue;
            };
            if let Some(value) = value.expression.as_expression()
                && is_css_prop_name(&name.name)
            {
                dynamic_values::collect_forwarded_css_props(value, resolver, &mut forwarded);
            }
        }
        forwarded
    }
}

impl<'a> Visit<'a> for Extractor<'_, '_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let mut dynamic_style_values = Vec::new();
        let collect_dynamic = self.verbose.is_some().then_some(&mut dynamic_style_values);
        if let Some(extracted) = jsx_react_runtime::extract_call(
            call,
            self.ctx,
            &self.react_runtime,
            self,
            collect_dynamic,
        ) {
            self.out.push(extracted);
        }
        if let Some(verbose) = self.verbose.as_deref_mut() {
            verbose
                .dynamic_style_values
                .append(&mut dynamic_style_values);
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_jsx_element(&mut self, jsx_el: &JSXElement<'a>) {
        let element = &jsx_el.opening_element;
        if let Some(resolved) = self.resolve_tag(&element.name) {
            let category = resolved.category;
            let tag_name = resolved.name.as_ref().to_owned();
            let alias = resolved.alias.into_owned();
            let emit_empty = resolved.emit_empty;
            let panda_owned = resolved.panda_owned;
            let rule_props = resolved.props;

            let styled_base = resolved.styled.map(StyledBinding::composed_base);
            let styled_intrinsic = resolved.styled.map(|binding| binding.intrinsic.clone());
            let has_styled_base = resolved.styled.is_some_and(StyledBinding::has_styles);
            let style = jsx_attributes_to_style_tree(
                &element.attributes,
                self.ctx.resolver,
                &self.ctx.config.jsx,
                &tag_name,
            );
            let mut style = match (styled_base, style) {
                (Some(base), style) => prepend_styled_base(base, style),
                (None, style) => style,
            };
            if let (Some(props), Some(tree)) = (rule_props, style.as_mut()) {
                retain_style_tree_props(tree, &|key| props.contains(key));
            }
            let kind = jsx_kind(&self.ctx.config.matchers, &tag_name, &alias);
            if self.verbose.is_some() {
                let forwarded = self.forwarded_css_attributes(&element.attributes);
                if let Some(verbose) = self.verbose.as_deref_mut() {
                    dynamic_values::collect_jsx(
                        kind,
                        panda_owned,
                        emit_empty,
                        style.as_ref(),
                        &forwarded,
                        &mut verbose.dynamic_style_values,
                    );
                }
            }
            let retain = self.retain_transform_facts;
            let retention = if retain {
                ProjectionRetention::Retain
            } else {
                ProjectionRetention::Discard
            };
            let (data, style) = project_style(style, retention);
            let mut data = data.unwrap_or_else(|| Literal::Object(vec![]));
            if !panda_owned && !emit_empty {
                self.ctx.config.jsx.retain_style_values(&mut data);
            }
            let data_empty = matches!(&data, Literal::Object(entries) if entries.is_empty());
            if data_empty && !emit_empty {
                walk::walk_jsx_element(self, jsx_el);
                return;
            }

            self.collect_jsx_source_facts(element, &tag_name);

            self.out.push(ExtractedJsx {
                category,
                kind,
                name: tag_name,
                alias,
                data,
                span: span_from_oxc(element.span),
                closing_span: if retain {
                    jsx_el
                        .closing_element
                        .as_ref()
                        .map(|closing| span_from_oxc(closing.span))
                } else {
                    None
                },
                attributes: if retain {
                    collect_jsx_attrs(&element.attributes)
                } else {
                    Vec::new()
                },
                panda_owned,
                style,
                source: element_source_facts(retain, styled_intrinsic, has_styled_base, element),
            });
        }
        walk::walk_jsx_element(self, jsx_el);
    }
}

/// `JSX.styled.div` → (`"JSX"`, `&JSX`, `["styled", "div"]`). The
/// reference is returned so callers can ask the resolver whether the
/// root is actually an imported binding.
fn flatten_member<'a>(
    member: &'a JSXMemberExpression<'_>,
) -> Option<(&'a str, &'a IdentifierReference<'a>, SmallVec<[&'a str; 3]>)> {
    let mut path = SmallVec::new();
    path.push(member.property.name.as_str());
    let mut current = &member.object;
    loop {
        match current {
            JSXMemberExpressionObject::IdentifierReference(id) => {
                path.reverse();
                return Some((id.name.as_str(), id, path));
            }
            JSXMemberExpressionObject::MemberExpression(inner) => {
                path.push(inner.property.name.as_str());
                current = &inner.object;
            }
            JSXMemberExpressionObject::ThisExpression(_) => return None,
        }
    }
}

fn element_source_facts(
    retain: bool,
    styled_intrinsic: Option<String>,
    styled_base: bool,
    element: &JSXOpeningElement<'_>,
) -> JsxSourceFacts {
    if !retain {
        return JsxSourceFacts::default();
    }
    JsxSourceFacts {
        kind: JsxSourceKind::Element,
        factory_intrinsic: styled_intrinsic
            .or_else(|| factory_intrinsic_from_jsx_name(&element.name)),
        styled_base,
        tag_name_span: Some(span_from_oxc(element.name.span())),
        type_arguments_span: element
            .type_arguments
            .as_ref()
            .map(|type_arguments| span_from_oxc(type_arguments.span)),
        ..Default::default()
    }
}

fn factory_intrinsic_from_jsx_name(name: &JSXElementName<'_>) -> Option<String> {
    match name {
        JSXElementName::MemberExpression(member) => Some(member.property.name.to_string()),
        _ => None,
    }
}

/// Puts a `styled()` chain's `base` underneath the element's own props, which
/// is the precedence the runtime factory gives them. `None` when the element's
/// styles are not a plain object, since only then is the ordering well defined.
fn prepend_styled_base(
    base: Vec<(String, StyleTree)>,
    style: Option<StyleTree>,
) -> Option<StyleTree> {
    let own = match style {
        None => StyleObject::default(),
        Some(StyleTree::Object(object)) => object,
        Some(_) => return None,
    };
    let mut entries = base;
    entries.extend(own.entries);
    Some(StyleTree::Object(StyleObject {
        entries,
        spreads: own.spreads,
    }))
}

pub(crate) fn factory_intrinsic_from_expression(expression: &Expression<'_>) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some(member.property.name.to_string()),
        _ => None,
    }
}

fn flatten_expr_member<'a>(
    member: &'a StaticMemberExpression<'a>,
) -> Option<(&'a str, &'a IdentifierReference<'a>, SmallVec<[&'a str; 3]>)> {
    let mut path = SmallVec::new();
    path.push(member.property.name.as_str());
    let mut current = &member.object;
    loop {
        match current {
            Expression::Identifier(id) => {
                path.reverse();
                return Some((id.name.as_str(), id, path));
            }
            Expression::StaticMemberExpression(inner) => {
                path.push(inner.property.name.as_str());
                current = &inner.object;
            }
            _ => return None,
        }
    }
}

fn join_path(path: &[&str]) -> String {
    let mut out = String::with_capacity(
        path.iter().map(|part| part.len()).sum::<usize>() + path.len().saturating_sub(1),
    );
    for (index, part) in path.iter().enumerate() {
        if index > 0 {
            out.push('.');
        }
        out.push_str(part);
    }
    out
}

pub(crate) fn merge_style_prop(
    out: &mut Vec<(String, Literal)>,
    jsx: &crate::JsxExtractionConfig,
    tag_name: &str,
    key: &str,
    value: Literal,
) {
    if jsx.should_extract_prop(tag_name, key) {
        Literal::upsert_object_entry(out, key.to_owned(), value);
    }
}

pub(crate) fn merge_style_props(
    out: &mut Vec<(String, Literal)>,
    jsx: &crate::JsxExtractionConfig,
    tag_name: &str,
    entries: Vec<(String, Literal)>,
) {
    for (key, value) in entries {
        merge_style_prop(out, jsx, tag_name, &key, value);
    }
}
