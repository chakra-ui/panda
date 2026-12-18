//! Serializable source-inspection data used by editor and lint tooling.

use pandacss_extractor::StyleSourceOwnerKind;
use pandacss_extractor::{
    DynamicStyleValueKind, ExtractedCall, ExtractedJsx, JsxKind, LineIndex, MatchCategory, TokenRef,
};
use pandacss_extractor::{StyleBlock, StyleSourceRef};
use pandacss_literal::Literal;
use pandacss_tokens::{ResolvedTokenPath, TokenDictionary};
use serde::Serialize;
use serde_json::Value;

use pandacss_extractor::{Diagnostic, SourceRange, Span};
use pandacss_system::System;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInspectionResult {
    pub usages: Vec<UsageSite>,
    pub diagnostics: Vec<Diagnostic>,
    pub calls: Vec<InspectionCall>,
    pub jsx: Vec<InspectionJsx>,
    pub token_refs: Vec<TokenRefSite>,
    pub component_entries: Vec<ComponentEntryRef>,
    pub style_entries: Vec<StyleEntryRef>,
    pub style_blocks: Vec<StyleBlock>,
    pub dynamic_values: Vec<DynamicValueSite>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicValueSite {
    pub kind: DynamicStyleValueKind,
    pub path: Vec<String>,
    pub span: Span,
    pub range: SourceRange,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSite {
    pub kind: UsageKind,
    /// Token path, canonical property, or recipe/pattern name.
    pub name: String,
    pub range: SourceRange,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UsageKind {
    Token,
    Property,
    Recipe,
    Pattern,
    Keyframe,
    /// `textStyles.<name>`, `layerStyles.<name>`, or `animationStyles.<name>`.
    Composition,
    #[serde(rename = "view-transition")]
    ViewTransition,
    #[serde(rename = "position-try")]
    PositionTry,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectionCall {
    pub category: MatchCategory,
    pub name: String,
    pub alias: String,
    pub data: Vec<InspectionArg>,
    pub span: Span,
    pub range: SourceRange,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectionArg {
    pub kind: InspectionArgKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InspectionArgKind {
    Value,
    Missing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectionJsx {
    pub category: MatchCategory,
    pub kind: JsxKind,
    pub name: String,
    pub alias: String,
    pub data: Value,
    pub span: Span,
    pub range: SourceRange,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenRefSite {
    pub path: String,
    pub span: Span,
    pub range: SourceRange,
    pub needs_css_var: bool,
    /// `true` when the call was `token.var(...)` rather than `token(...)`.
    pub is_var: bool,
    pub resolved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<TokenValueRef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentEntryRef {
    pub kind: ComponentEntryKind,
    pub name: String,
    pub span: Span,
    pub range: SourceRange,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentEntryKind {
    JsxComponent,
    JsxPattern,
    JsxRecipe,
    JsxSlotRecipe,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleEntryRef {
    pub kind: StyleEntryKind,
    pub syntax: StyleEntrySyntax,
    pub origin: StyleEntryOrigin,
    pub owner: StyleEntryOwner,
    pub span: Span,
    pub range: SourceRange,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_span: Option<Span>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_span: Option<Span>,
    pub path: Vec<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shorthand_of: Option<String>,
    pub source_value: Value,
    pub resolved_value: Value,
    pub fixable: StyleEntryFixability,
    /// Source span of each string leaf, so fixers can target the exact literal.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub value_spans: Vec<ValueSpanRef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueSpanRef {
    pub value: String,
    pub span: Span,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<TokenValueRef>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenValueRef {
    pub path: String,
    pub category: String,
    pub category_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modifier: Option<String>,
    pub semantic: bool,
    pub semantic_category: bool,
}

/// Enclosing style owner (call or JSX element); `(owner, parent path)` groups
/// sibling entries from one style block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleEntryOwner {
    pub kind: StyleSourceOwnerKind,
    pub index: u32,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum StyleEntryKind {
    Utility,
    Condition,
    Selector,
    RecipeVariant,
    PatternProp,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum StyleEntrySyntax {
    CssCall,
    JsxProp,
    JsxStyleProp,
    RecipeCall,
    PatternCall,
    TemplateStyle,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleEntryOrigin {
    Local,
    CrossFile,
    Generated,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleEntryFixability {
    ReportOnly,
    Safe,
}

pub(crate) fn call_view(call: &ExtractedCall, range: SourceRange) -> InspectionCall {
    InspectionCall {
        category: call.category,
        name: call.name.clone(),
        alias: call.alias.clone(),
        data: call
            .data
            .iter()
            .map(|arg| match arg {
                Some(value) => InspectionArg {
                    kind: InspectionArgKind::Value,
                    value: Some(literal_value(value)),
                },
                None => InspectionArg {
                    kind: InspectionArgKind::Missing,
                    value: None,
                },
            })
            .collect(),
        span: call.span,
        range,
    }
}

pub(crate) fn jsx_view(jsx: &ExtractedJsx, range: SourceRange) -> InspectionJsx {
    InspectionJsx {
        category: jsx.category,
        kind: jsx.kind,
        name: jsx.name.clone(),
        alias: jsx.alias.clone(),
        data: literal_value(&jsx.data),
        span: jsx.span,
        range,
    }
}

pub(crate) fn token_ref_site(
    token_ref: &TokenRef,
    line_index: &LineIndex,
    tokens: Option<&TokenDictionary>,
) -> TokenRefSite {
    reference_site(
        &token_ref.path,
        token_ref.span,
        token_ref.needs_css_var,
        token_ref.is_var,
        line_index,
        tokens,
    )
}

pub(crate) fn embedded_token_ref_site(
    path: &str,
    span: Span,
    line_index: &LineIndex,
    tokens: &TokenDictionary,
) -> TokenRefSite {
    reference_site(path, span, true, false, line_index, Some(tokens))
}

fn reference_site(
    path: &str,
    span: Span,
    needs_css_var: bool,
    is_var: bool,
    line_index: &LineIndex,
    tokens: Option<&TokenDictionary>,
) -> TokenRefSite {
    let range = line_index.locate_range(span.start, span.end);
    let category = path
        .split_once('.')
        .map(|(category, _)| category.to_owned());
    let token = tokens
        .and_then(|dict| {
            dict.token(path)
                .map(|token| dict.token_metadata(token, None))
        })
        .map(token_value_ref);
    TokenRefSite {
        path: path.to_owned(),
        span,
        range,
        needs_css_var,
        is_var,
        resolved: tokens.is_some_and(|dict| dict.token(path).is_some()),
        category,
        token,
    }
}

pub(crate) fn component_entry(
    system: &System,
    jsx: &ExtractedJsx,
    range: &SourceRange,
) -> ComponentEntryRef {
    let recipe_names = system.jsx_recipe_names(&jsx.name);
    let recipe = recipe_names.first().map(|name| (*name).to_owned());
    let slot = recipe
        .as_deref()
        .and_then(|name| system.jsx_recipe_slot(name, &jsx.name))
        .map(ToOwned::to_owned);
    let pattern = matches!(jsx.kind, JsxKind::Pattern)
        .then(|| system.jsx_pattern_name(&jsx.name))
        .flatten()
        .map(ToOwned::to_owned);
    let kind = match jsx.kind {
        JsxKind::Pattern => ComponentEntryKind::JsxPattern,
        JsxKind::Recipe if slot.is_some() => ComponentEntryKind::JsxSlotRecipe,
        JsxKind::Recipe => ComponentEntryKind::JsxRecipe,
        _ => ComponentEntryKind::JsxComponent,
    };

    ComponentEntryRef {
        kind,
        name: jsx.name.clone(),
        span: jsx.span,
        range: *range,
        recipe,
        slot,
        pattern,
    }
}

pub(crate) struct StyleEntryInput<'a> {
    pub(crate) kind: StyleEntryKind,
    pub(crate) syntax: StyleEntrySyntax,
    pub(crate) owner: StyleEntryOwner,
    pub(crate) name: &'a str,
    pub(crate) canonical: Option<&'a str>,
    pub(crate) value: &'a Literal,
    pub(crate) span: Span,
    pub(crate) range: &'a SourceRange,
    pub(crate) path: &'a [String],
    pub(crate) source_ref: Option<&'a StyleSourceRef>,
    pub(crate) source_range: Option<SourceRange>,
    pub(crate) value_spans: Vec<ValueSpanRef>,
}

pub(crate) fn style_entry(input: &StyleEntryInput<'_>) -> StyleEntryRef {
    let source_ref = input.source_ref;
    StyleEntryRef {
        kind: input.kind,
        syntax: input.syntax,
        owner: input.owner,
        origin: source_ref.map_or(StyleEntryOrigin::Generated, |_| StyleEntryOrigin::Local),
        span: source_ref.map_or(input.span, |source_ref| source_ref.span),
        range: input.source_range.unwrap_or(*input.range),
        key_span: source_ref.map(|source_ref| source_ref.key_span),
        value_span: source_ref.and_then(|source_ref| source_ref.value_span),
        path: input.path.to_vec(),
        name: input.name.to_owned(),
        canonical_name: input.canonical.map(ToOwned::to_owned),
        shorthand_of: input.canonical.map(ToOwned::to_owned),
        source_value: literal_value(input.value),
        resolved_value: literal_value(input.value),
        fixable: source_ref.map_or(StyleEntryFixability::ReportOnly, |source_ref| {
            if source_ref.is_safe_local_property() {
                StyleEntryFixability::Safe
            } else {
                StyleEntryFixability::ReportOnly
            }
        }),
        value_spans: input.value_spans.clone(),
    }
}

fn literal_value(value: &Literal) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

pub(crate) fn token_value_ref(resolved: ResolvedTokenPath) -> TokenValueRef {
    TokenValueRef {
        path: resolved.path,
        category: resolved.category.as_str().to_owned(),
        category_path: resolved.category_path,
        modifier: resolved.modifier,
        semantic: resolved.semantic,
        semantic_category: resolved.semantic_category,
    }
}
