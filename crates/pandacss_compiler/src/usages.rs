//! Position-carrying source inspection for tooling (reporting, lint, IDE).
//! `inspect_file_source()` re-extracts a file and classifies each site (token,
//! property, recipe, pattern, keyframe, composition) using the engine's own token
//! dictionary, utilities, and keyframes.

use pandacss_encoder::ConditionMatcher;
use pandacss_extractor::{
    DynamicStyleValue, DynamicStyleValueKind, ExtractedCall, ExtractedJsx, LineIndex,
    MatchCategory, StyleSourceOwnerKind, StyleSourceRef, extract_verbose,
};
use pandacss_literal::Literal;
use pandacss_shared::parse_first_that_works_value;
use pandacss_tokens::{ResolvedTokenPath, TokenCategory, TokenDictionary, TokenSuggestion};
use pandacss_utility::{Utility, token_references};
use rustc_hash::FxHashMap;

use crate::inspection::{
    DynamicValueSite, FileInspectionResult, StyleEntryInput, StyleEntryKind, StyleEntryOwner,
    StyleEntryRef, StyleEntrySyntax, UsageKind, UsageSite, ValueSpanRef, call_view,
    component_entry, jsx_view, style_entry, token_ref_site, token_value_ref,
};
use pandacss_config::UserConfig;
use pandacss_encoder::ConditionSet;
use pandacss_extractor::{JsxKind, SourceRange, Span};
use pandacss_stylesheet::{StyleReference, StyleReferences};
use pandacss_system::{
    SourceStyleKind, SourceStylePathSegment, System, visit_call_style_objects,
    visit_call_style_strings, visit_jsx_style_strings,
};

struct Cx<'a> {
    utility: Option<&'a Utility>,
    tokens: Option<&'a TokenDictionary>,
    conditions: &'a ConditionSet,
    /// The stylesheet's own answer to what a value references, so reports and emission agree.
    references: Option<StyleReferences<'a>>,
}

/// Classifies every Panda usage in a file with its source range, plus
/// file-local diagnostics. On-demand — not part of the build path.
#[must_use]
pub fn inspect_file_source(
    system: &System,
    config: &UserConfig,
    path: &str,
    source: &str,
) -> FileInspectionResult {
    let mut result = extract_verbose(source, path, system.extractor_config());
    let line_index = LineIndex::new(source);
    pandacss_project::append_usage_diagnostics(
        system,
        &result.calls,
        &result.jsx,
        &line_index,
        &mut result.diagnostics,
    );
    let dict = system.token_dictionary();
    let cx = Cx {
        utility: system.utility(),
        tokens: dict.as_deref(),
        conditions: system.conditions(),
        references: system
            .value_utility()
            .map(|utility| StyleReferences::new(config, utility, dict.as_deref())),
    };

    let mut sites = Vec::new();
    let mut style_entries = Vec::new();
    let mut component_entries = Vec::new();
    let source_refs = source_ref_map(&result.style_source_refs);

    {
        let call_ctx = CallStyleCtx {
            system,
            cx: &cx,
            line_index: &line_index,
            source_refs: &source_refs,
        };
        let mut accum = InspectAccum {
            sites: &mut sites,
            style_entries: &mut style_entries,
        };
        for (index, call) in result.calls.iter().enumerate() {
            collect_call_styles(call, index, &call_ctx, &mut accum);
        }
        for (index, jsx) in result.jsx.iter().enumerate() {
            let range = line_index.locate_range(jsx.span.start, jsx.span.end);
            component_entries.push(component_entry(system, jsx, &range));
            collect_jsx_styles(jsx, index, range, &call_ctx, &mut accum);
        }
    }

    result
        .diagnostics
        .extend(crate::condition_order::condition_order_diagnostics(
            config,
            &style_entries,
            |key| is_nesting(key, &cx),
        ));

    // `token()`/`token.var()` resolve to a value/var during extraction, so
    // the path only comes from the extractor's captured refs. The span is
    // the call itself — tighter than the enclosing style call.
    for token_ref in &result.token_refs {
        let range = line_index.locate_range(token_ref.span.start, token_ref.span.end);
        sites.push(site(UsageKind::Token, &token_ref.path, &range));
    }
    let token_refs = result
        .token_refs
        .iter()
        .map(|token_ref| token_ref_site(token_ref, &line_index, cx.tokens))
        .chain(style_value_token_refs(
            system,
            &result.calls,
            &result.jsx,
            source,
            &source_refs,
            &line_index,
        ))
        .collect();

    FileInspectionResult {
        usages: sites,
        diagnostics: result.diagnostics,
        calls: result
            .calls
            .iter()
            .map(|call| {
                call_view(
                    call,
                    line_index.locate_range(call.span.start, call.span.end),
                )
            })
            .collect(),
        jsx: result
            .jsx
            .iter()
            .map(|jsx| jsx_view(jsx, line_index.locate_range(jsx.span.start, jsx.span.end)))
            .collect(),
        token_refs,
        component_entries,
        style_entries,
        style_blocks: std::mem::take(&mut result.style_blocks),
        dynamic_values: result
            .dynamic_style_values
            .into_iter()
            .filter(|value| !covered_by_static_css(value, config, system.utility()))
            .map(|value| DynamicValueSite {
                kind: value.kind,
                range: line_index.locate_range(value.span.start, value.span.end),
                path: value.path,
                span: value.span,
            })
            .collect(),
    }
}

fn covered_by_static_css(
    value: &DynamicStyleValue,
    config: &UserConfig,
    utility: Option<&Utility>,
) -> bool {
    let ([property], DynamicStyleValueKind::Value | DynamicStyleValueKind::Fallback) =
        (value.path.as_slice(), value.kind)
    else {
        return false;
    };
    let canonical = |name| utility.map_or(name, |utility| utility.resolve_shorthand(name));
    let property = canonical(property.as_str());
    config
        .static_css
        .get("css")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(pandacss_config::static_css_rule_properties)
        .any(|(name, values)| {
            canonical(name.as_str()) == property
                && (values == "*"
                    || values
                        .as_array()
                        .is_some_and(|values| values.iter().any(|value| value == "*")))
        })
        && utility.is_some_and(|utility| !utility.property_keys(property).is_empty())
}

/// Tokens carrying `value` on `prop`, ranked with safe equivalents first.
/// The lint rule lists these and lets the developer choose.
#[must_use]
pub fn suggest_tokens(system: &System, prop: &str, value: &str) -> Vec<TokenSuggestion> {
    let Some(utility) = system.utility() else {
        return Vec::new();
    };
    let canonical = utility.resolve_shorthand(prop);
    let Some(category) = utility.token_category(canonical) else {
        return Vec::new();
    };
    let Some(dict) = system.token_dictionary() else {
        return Vec::new();
    };
    dict.suggest_tokens(&TokenCategory::from_path_segment(category), value)
}

/// Semantic tokens that carry the same value as `path`, ranked for tooling.
#[must_use]
pub fn suggest_semantic_tokens(system: &System, path: &str) -> Vec<TokenSuggestion> {
    let Some(dict) = system.token_dictionary() else {
        return Vec::new();
    };
    dict.suggest_semantic_tokens(path)
}

type SourceRefKey = (StyleSourceOwnerKind, u32, Vec<String>);

fn source_ref_map(refs: &[StyleSourceRef]) -> FxHashMap<SourceRefKey, &StyleSourceRef> {
    let mut map = FxHashMap::default();
    for source_ref in refs {
        map.insert(
            (
                source_ref.owner.kind,
                source_ref.owner.index,
                source_ref.path.clone(),
            ),
            source_ref,
        );
    }
    map
}

/// Shared lookup context for classifying one extracted call.
struct CallStyleCtx<'a, 'source> {
    system: &'a System,
    cx: &'a Cx<'a>,
    line_index: &'a LineIndex<'source>,
    source_refs: &'a FxHashMap<SourceRefKey, &'a StyleSourceRef>,
}

/// Mutable inspection outputs threaded through call/recipe walkers.
struct InspectAccum<'a> {
    sites: &'a mut Vec<UsageSite>,
    style_entries: &'a mut Vec<StyleEntryRef>,
}

/// Classifies one extracted call and collects its usages + style entries:
/// `css({...})`, the recipe factories, and recipe/pattern call sites.
fn collect_call_styles(
    call: &ExtractedCall,
    index: usize,
    ctx: &CallStyleCtx<'_, '_>,
    accum: &mut InspectAccum<'_>,
) {
    let range = ctx.line_index.locate_range(call.span.start, call.span.end);
    let collector = StyleEntryCollector {
        cx: ctx.cx,
        span: call.span,
        range,
        line_index: ctx.line_index,
        source_refs: ctx.source_refs,
        owner_kind: StyleSourceOwnerKind::Call,
        owner_index: u32::try_from(index).unwrap_or(u32::MAX),
        pattern_properties: (call.category == MatchCategory::Pattern)
            .then(|| ctx.system.pattern_property_styles(&call.name))
            .flatten(),
    };
    match (call.category, call.name.as_str()) {
        (MatchCategory::Recipe, _) => accum
            .sites
            .push(site(UsageKind::Recipe, &call.name, &range)),
        (MatchCategory::Pattern, _) => {
            accum
                .sites
                .push(site(UsageKind::Pattern, &call.name, &range));
        }
        (MatchCategory::Jsx, _) => {
            if let Some(recipe) = call.jsx_recipe_ident.as_deref() {
                accum.sites.push(site(UsageKind::Recipe, recipe, &range));
            }
        }
        (MatchCategory::Css, "positionTry" | "viewTransition") => {
            if let Some(Literal::String(name)) = call.data.first().and_then(Option::as_ref) {
                let kind = if call.name == "positionTry" {
                    UsageKind::PositionTry
                } else {
                    UsageKind::ViewTransition
                };
                accum.sites.push(site(kind, name, &range));
            }
        }
        _ => {}
    }
    visit_call_style_objects(call, |kind, path, entries| {
        let syntax = match kind {
            SourceStyleKind::Css => StyleEntrySyntax::CssCall,
            SourceStyleKind::Recipe => StyleEntrySyntax::RecipeCall,
            SourceStyleKind::Jsx => StyleEntrySyntax::JsxProp,
            SourceStyleKind::Pattern => StyleEntrySyntax::PatternCall,
        };
        if kind == SourceStyleKind::Jsx {
            walk_jsx_style_props(entries, ctx.cx, &range, accum.sites);
        } else if kind != SourceStyleKind::Pattern {
            walk_object(entries, ctx.cx, &range, accum.sites);
        }
        collector.collect(
            entries,
            syntax,
            &mut path.iter().map(ToString::to_string).collect(),
            accum.style_entries,
        );
    });
}

fn collect_jsx_styles(
    jsx: &ExtractedJsx,
    index: usize,
    range: SourceRange,
    ctx: &CallStyleCtx<'_, '_>,
    accum: &mut InspectAccum<'_>,
) {
    match jsx.category {
        MatchCategory::Recipe => {
            accum.sites.push(site(UsageKind::Recipe, &jsx.name, &range));
            return;
        }
        MatchCategory::Pattern => accum
            .sites
            .push(site(UsageKind::Pattern, &jsx.name, &range)),
        _ => {}
    }
    let Literal::Object(entries) = &jsx.data else {
        return;
    };
    if jsx.category != MatchCategory::Pattern {
        walk_jsx_style_props(entries, ctx.cx, &range, accum.sites);
    }
    StyleEntryCollector {
        cx: ctx.cx,
        span: jsx.span,
        range,
        line_index: ctx.line_index,
        source_refs: ctx.source_refs,
        owner_kind: StyleSourceOwnerKind::Jsx,
        owner_index: u32::try_from(index).unwrap_or(u32::MAX),
        pattern_properties: (jsx.kind == JsxKind::Pattern)
            .then(|| ctx.system.pattern_property_styles(&jsx.name))
            .flatten(),
    }
    .collect(
        entries,
        StyleEntrySyntax::JsxProp,
        &mut Vec::new(),
        accum.style_entries,
    );
}

struct StyleEntryCollector<'a, 'source> {
    cx: &'a Cx<'a>,
    span: Span,
    range: SourceRange,
    line_index: &'a LineIndex<'source>,
    source_refs: &'a FxHashMap<SourceRefKey, &'a StyleSourceRef>,
    owner_kind: StyleSourceOwnerKind,
    owner_index: u32,
    pattern_properties: Option<&'a FxHashMap<String, bool>>,
}

impl StyleEntryCollector<'_, '_> {
    fn owner(&self) -> StyleEntryOwner {
        StyleEntryOwner {
            kind: self.owner_kind,
            index: self.owner_index,
        }
    }

    fn collect(
        &self,
        entries: &[(String, Literal)],
        syntax: StyleEntrySyntax,
        path: &mut Vec<String>,
        out: &mut Vec<StyleEntryRef>,
    ) {
        for (key, value) in entries {
            let is_nesting_key = is_nesting(key, self.cx);
            path.push(key.clone());
            if syntax == StyleEntrySyntax::JsxProp
                && is_jsx_css_prop(key)
                && matches!(
                    value,
                    Literal::Object(_) | Literal::Array(_) | Literal::Conditional(_)
                )
            {
                self.collect_css_prop(value, path, out);
                path.pop();
                continue;
            }
            let source_ref = self.source_ref(path);
            let source_range = source_ref.map(|source_ref| {
                self.line_index
                    .locate_range(source_ref.span.start, source_ref.span.end)
            });
            if is_nesting_key {
                let kind = if is_raw_selector(key) {
                    StyleEntryKind::Selector
                } else {
                    StyleEntryKind::Condition
                };
                out.push(style_entry(&StyleEntryInput {
                    kind,
                    syntax,
                    owner: self.owner(),
                    name: key,
                    canonical: None,
                    value,
                    span: self.span,
                    range: &self.range,
                    path,
                    source_ref,
                    source_range,
                    value_spans: Vec::new(),
                }));
                if let Literal::Object(nested) = value {
                    self.collect(nested, syntax, path, out);
                }
            } else {
                // `Some(is_style)` for a prop the pattern declares; its transform reads the key by name.
                let declared = self.declared_pattern_prop(key).filter(|_| path.len() == 1);
                let canonical = self
                    .cx
                    .utility
                    .filter(|_| declared.is_none())
                    .map(|utility| utility.resolve_shorthand(key))
                    .filter(|canonical| *canonical != key);
                let is_known = self.cx.utility.is_some_and(|utility| utility.is_known(key));
                let kind = entry_kind(declared, is_known, syntax);
                let token_lookup = (kind == StyleEntryKind::Utility).then(|| ValueTokenLookup {
                    prop: key,
                    category: self
                        .cx
                        .utility
                        .and_then(|utility| utility.token_category(key))
                        .map(TokenCategory::from_path_segment),
                });
                out.push(style_entry(&StyleEntryInput {
                    kind,
                    syntax,
                    owner: self.owner(),
                    name: key,
                    canonical,
                    value,
                    span: self.span,
                    range: &self.range,
                    path,
                    source_ref,
                    source_range,
                    value_spans: self.value_spans(path, value, token_lookup.as_ref()),
                }));
            }
            path.pop();
        }
    }

    fn collect_css_prop(
        &self,
        value: &Literal,
        path: &mut Vec<String>,
        out: &mut Vec<StyleEntryRef>,
    ) {
        match value {
            Literal::Object(nested) => {
                self.collect(nested, StyleEntrySyntax::JsxStyleProp, path, out);
            }
            Literal::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    path.push(index.to_string());
                    self.collect_css_prop(item, path, out);
                    path.pop();
                }
            }
            Literal::Conditional(branches) => {
                for branch in branches {
                    self.collect_css_prop(branch, path, out);
                }
            }
            _ => {}
        }
    }

    fn declared_pattern_prop(&self, key: &str) -> Option<bool> {
        self.pattern_properties?.get(key).copied()
    }

    fn source_ref(&self, path: &[String]) -> Option<&StyleSourceRef> {
        self.source_refs
            .get(&(self.owner_kind, self.owner_index, path.to_vec()))
            .copied()
    }

    fn value_spans(
        &self,
        path: &[String],
        value: &Literal,
        token_lookup: Option<&ValueTokenLookup>,
    ) -> Vec<ValueSpanRef> {
        let mut out = Vec::new();
        let mut path = path.to_vec();
        self.collect_value_spans(&mut path, value, token_lookup, &mut out);
        out
    }

    fn collect_value_spans(
        &self,
        path: &mut Vec<String>,
        value: &Literal,
        token_lookup: Option<&ValueTokenLookup>,
        out: &mut Vec<ValueSpanRef>,
    ) {
        match value {
            Literal::String(text) | Literal::Token { value: text, .. } => {
                if let Some(source_ref) = self.source_ref(path)
                    && let Some(span) = source_ref.value_span
                {
                    let token = self
                        .cx
                        .tokens
                        .zip(token_lookup)
                        .and_then(|(dict, lookup)| self.resolve_value_token(dict, lookup, text))
                        .map(token_value_ref);
                    out.push(ValueSpanRef {
                        value: text.clone(),
                        span,
                        token,
                    });
                }
            }
            Literal::Object(entries) => {
                for (key, nested) in entries {
                    path.push(key.clone());
                    self.collect_value_spans(path, nested, token_lookup, out);
                    path.pop();
                }
            }
            Literal::Array(items) => {
                for (index, nested) in items.iter().enumerate() {
                    path.push(index.to_string());
                    self.collect_value_spans(path, nested, token_lookup, out);
                    path.pop();
                }
            }
            _ => {}
        }
    }

    fn resolve_value_token(
        &self,
        dict: &TokenDictionary,
        lookup: &ValueTokenLookup,
        text: &str,
    ) -> Option<ResolvedTokenPath> {
        if let Some(category) = &lookup.category {
            return dict.resolve_token_path(category, text);
        }
        let token = self.cx.utility?.value_map_token(lookup.prop, text)?;
        Some(dict.token_metadata(token, None))
    }
}

/// How a utility's values map to tokens: a `values: 'spacing'` category, or a value map.
struct ValueTokenLookup<'a> {
    prop: &'a str,
    category: Option<TokenCategory>,
}

/// A style object: keys are properties, conditions, or raw selectors.
fn walk_object(
    entries: &[(String, Literal)],
    cx: &Cx,
    range: &SourceRange,
    sites: &mut Vec<UsageSite>,
) {
    for (key, value) in entries {
        if is_nesting(key, cx) {
            if let Literal::Object(nested) = value {
                walk_object(nested, cx, range, sites);
            }
        } else {
            walk_prop(key, value, cx, range, sites);
        }
    }
}

fn walk_jsx_style_props(
    entries: &[(String, Literal)],
    cx: &Cx,
    range: &SourceRange,
    sites: &mut Vec<UsageSite>,
) {
    for (key, value) in entries {
        if is_jsx_css_prop(key) {
            walk_css_prop(value, cx, range, sites);
        } else if is_nesting(key, cx) {
            if let Literal::Object(nested) = value {
                walk_jsx_style_props(nested, cx, range, sites);
            }
        } else {
            walk_prop(key, value, cx, range, sites);
        }
    }
}

fn walk_css_prop(value: &Literal, cx: &Cx, range: &SourceRange, sites: &mut Vec<UsageSite>) {
    match value {
        Literal::Object(nested) => walk_object(nested, cx, range, sites),
        Literal::Array(items) | Literal::Conditional(items) => {
            for item in items {
                walk_css_prop(item, cx, range, sites);
            }
        }
        _ => {}
    }
}

/// One property and its value (descending responsive arrays + per-prop conditions).
fn walk_prop(
    prop: &str,
    value: &Literal,
    cx: &Cx,
    range: &SourceRange,
    sites: &mut Vec<UsageSite>,
) {
    match value {
        Literal::String(raw) | Literal::Token { value: raw, .. } => {
            let canonical = cx
                .utility
                .map_or(prop, |utility| utility.resolve_shorthand(prop));
            sites.push(site(UsageKind::Property, canonical, range));

            // A `Literal::Token` already reports its path through `token_refs`.
            if !matches!(value, Literal::Token { .. })
                && let Some(references) = &cx.references
            {
                // Each `firstThatWorks` member is a value in its own right.
                let members =
                    parse_first_that_works_value(raw).unwrap_or_else(|| vec![raw.as_str()]);
                let mut seen = rustc_hash::FxHashSet::default();
                for member in members {
                    let member = serde_json::Value::String(member.to_owned());
                    for reference in references.property(prop, &member) {
                        if seen.insert(reference.clone()) {
                            push_reference_site(reference, range, sites);
                        }
                    }
                }
            }
        }
        Literal::Number(_) | Literal::Bool(_) => {
            let canonical = cx
                .utility
                .map_or(prop, |utility| utility.resolve_shorthand(prop));
            sites.push(site(UsageKind::Property, canonical, range));
        }
        Literal::Array(items) | Literal::Conditional(items) => {
            for item in items {
                walk_prop(prop, item, cx, range, sites);
            }
        }
        // Per-prop conditions: `{ base: 'red.500', _hover: 'blue.500' }`.
        Literal::Object(entries) => {
            for (_, nested) in entries {
                walk_prop(prop, nested, cx, range, sites);
            }
        }
        Literal::Null => {}
    }
}

/// A token, keyframe, or composition the written value references. Utilities are
/// already reported as the property site.
fn push_reference_site(reference: StyleReference, range: &SourceRange, sites: &mut Vec<UsageSite>) {
    let (kind, name) = match reference {
        StyleReference::Token(path) => (UsageKind::Token, path),
        StyleReference::Keyframe(name) => (UsageKind::Keyframe, name),
        StyleReference::Composition(path) => (UsageKind::Composition, path),
        StyleReference::Utility(_) => return,
    };
    sites.push(UsageSite {
        kind,
        name,
        range: *range,
    });
}

fn style_value_token_refs(
    system: &System,
    calls: &[ExtractedCall],
    jsx: &[ExtractedJsx],
    source: &str,
    source_refs: &FxHashMap<SourceRefKey, &StyleSourceRef>,
    line_index: &LineIndex<'_>,
) -> Vec<crate::inspection::TokenRefSite> {
    let Some(dict) = system.token_dictionary() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut collect = |kind, index, owner_span, path: &[SourceStylePathSegment<'_>], text: &str| {
        let references = token_references(text, &dict);
        if references.is_empty() {
            return;
        }
        let leaf = source_refs
            .get(&(kind, index, path.iter().map(ToString::to_string).collect()))
            .and_then(|source_ref| source_ref.value_span);
        let base = leaf.and_then(|leaf| {
            let literal = source.get(leaf.start as usize..leaf.end as usize)?;
            Some(leaf.start as usize + literal.find(text)?)
        });
        for (reference, range) in references {
            let span = base
                .and_then(|base| {
                    Some(Span {
                        start: u32::try_from(base + range.start).ok()?,
                        end: u32::try_from(base + range.end).ok()?,
                    })
                })
                .or(leaf)
                .unwrap_or(owner_span);
            out.push(crate::inspection::embedded_token_ref_site(
                reference, span, line_index, &dict,
            ));
        }
    };
    for (index, call) in calls.iter().enumerate() {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        visit_call_style_strings(system, call, |path, text| {
            collect(StyleSourceOwnerKind::Call, index, call.span, path, text);
        });
    }
    for (index, jsx) in jsx.iter().enumerate() {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        visit_jsx_style_strings(system, jsx, |path, text| {
            collect(StyleSourceOwnerKind::Jsx, index, jsx.span, path, text);
        });
    }
    out
}

/// `declared` is `Some(is_style)` for a prop the pattern declares.
fn entry_kind(declared: Option<bool>, is_known: bool, syntax: StyleEntrySyntax) -> StyleEntryKind {
    if declared == Some(false) {
        return StyleEntryKind::PatternProp;
    }
    if is_known {
        return StyleEntryKind::Utility;
    }
    if declared.is_some() {
        return StyleEntryKind::PatternProp;
    }

    match syntax {
        StyleEntrySyntax::PatternCall => StyleEntryKind::PatternProp,
        StyleEntrySyntax::RecipeCall => StyleEntryKind::RecipeVariant,
        _ => StyleEntryKind::Unknown,
    }
}

/// A key that nests a style object rather than naming a property: a
/// condition, a raw selector (`&:hover`), or an at-rule (`@media`).
fn is_nesting(key: &str, cx: &Cx) -> bool {
    cx.conditions.is_condition(key) || is_raw_selector(key)
}

fn is_raw_selector(key: &str) -> bool {
    key.starts_with('&') || key.starts_with('@') || key.contains('&')
}

fn is_jsx_css_prop(key: &str) -> bool {
    key == "css" || key.ends_with("Css")
}

fn site(kind: UsageKind, name: &str, range: &SourceRange) -> UsageSite {
    UsageSite {
        kind,
        name: name.to_owned(),
        range: *range,
    }
}
