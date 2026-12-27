//! JSX opening-element rewrites.

use std::fmt::Write as _;

use pandacss_config::JsxFramework;
use pandacss_extractor::{
    ExtractedJsx, JsxExtractionConfig, JsxKind, StyleObject, StyleSpread, StyleTree,
    project_literal,
};
use pandacss_literal::Literal;
use pandacss_shared::Span;

use pandacss_system::PatternTransformFn;
use pandacss_system::System;

use super::helper::{self, CX_HELPER_LOCAL};
use super::jsx_parse::{
    ConditionalSpreadPlan, ParsedAttribute, ParsedOpeningElement, SpreadSyntax,
};
use super::jsx_shared::{
    ElementTag, SelectedSlots, plan_class_name, plan_slot_spreads, resolve_element_tag,
    select_slots, should_skip_style_prop, style_slots_should_skip,
};
use super::plan::{HelperCxMode, Rewrite, TransformHelperFacts};
use super::style_lower;

pub(super) fn rewrites_for_jsx_opening_element(
    system: &System,
    source: &str,
    jsx: &ExtractedJsx,
    helper_cx: HelperCxMode,
    mut pattern_transform: Option<&mut PatternTransformFn<'_>>,
) -> Vec<Rewrite> {
    let parsed =
        ParsedOpeningElement::from_ast(source, &jsx.attributes, jsx.closing_span.is_none());
    if jsx.kind == JsxKind::Recipe {
        return recipe_style_prop_rewrite(
            system,
            source,
            jsx,
            &parsed,
            helper_cx,
            pattern_transform,
        )
        .map_or_else(Vec::new, |rewrite| vec![rewrite]);
    }
    if let Some(rewrite) = partial_fold_rewrite(
        system,
        source,
        jsx,
        &parsed,
        helper_cx,
        pattern_transform.as_deref_mut(),
    ) {
        return vec![rewrite];
    }
    let Some(spread_plan) = plan_slot_spreads(
        system,
        source,
        jsx,
        &parsed.attributes,
        SpreadSyntax::JsxAttribute,
    ) else {
        return Vec::new();
    };
    if parsed.has_unresolved_as_prop()
        || style_slots_should_skip(
            system,
            source,
            jsx,
            &parsed.attributes,
            pattern_transform.as_deref_mut(),
        )
    {
        return Vec::new();
    }
    let class_attr = system.extractor_config().class_attribute;
    let Some(class_name) = plan_class_name(
        system,
        source,
        jsx,
        parsed.existing_class_name(class_attr),
        helper_cx,
        pattern_transform,
    ) else {
        return Vec::new();
    };
    let Some(tag) = resolve_element_tag(system, jsx, Some(&parsed.attributes), None) else {
        return Vec::new();
    };

    let runtime_spread = match &spread_plan {
        ConditionalSpreadPlan::Runtime(rewrite) => Some(rewrite),
        ConditionalSpreadPlan::StyleOnly => None,
    };
    let Some(mut selected) =
        select_slots(system, jsx, &parsed.attributes, &class_name, runtime_spread)
    else {
        return Vec::new();
    };
    let type_arguments = match (&tag, jsx.source.type_arguments_span) {
        (ElementTag::Component(_), Some(span)) => {
            let Some(text) = super::resolve::span_slice(source, span) else {
                return Vec::new();
            };
            selected.preserved.push(span);
            Some(text)
        }
        _ => None,
    };
    let content = print_opening_element(&tag, type_arguments, &parsed, &selected, &class_name);
    let mut rewrites = vec![Rewrite {
        start: jsx.span.start,
        end: jsx.span.end,
        content,
        preserved: selected.preserved,
        helper: TransformHelperFacts {
            needs_cx: class_name.needs_cx,
            ..TransformHelperFacts::none()
        },
    }];

    if let Some(closing) = closing_tag_rewrite(jsx, &tag) {
        rewrites.push(closing);
    }

    rewrites
}

/// Fold a recipe element's style props into `className`.
///
/// The component behind a recipe's `jsx: [...]` is the user's: it picks its own
/// element and resolves the recipe itself, so the tag and variant props stay.
fn recipe_style_prop_rewrite(
    system: &System,
    source: &str,
    jsx: &ExtractedJsx,
    parsed: &ParsedOpeningElement,
    helper_cx: HelperCxMode,
    pattern_transform: Option<&mut PatternTransformFn<'_>>,
) -> Option<Rewrite> {
    // A spread can hold style props, variant props, or its own `className`.
    if parsed.attributes.iter().any(ParsedAttribute::is_spread) {
        return None;
    }
    let extractor = system.extractor_config();
    let class_attr = extractor.class_attribute;
    let variant_props = system.jsx_recipe_variant_props(&jsx.name);

    let folds = |attr: &ParsedAttribute| {
        attr.name
            .as_deref()
            .is_some_and(|name| !variant_props.contains(name))
            && folds_into_class_name(attr, &extractor.jsx, &jsx.name, class_attr)
    };
    if !parsed.attributes.iter().any(folds) {
        return None;
    }

    let StyleTree::Object(object) = jsx.style.as_ref()? else {
        return None;
    };
    let style_only = StyleTree::Object(StyleObject {
        entries: object
            .entries
            .iter()
            .filter(|(key, _)| !variant_props.contains(key.as_str()))
            .cloned()
            .collect(),
        spreads: Vec::new(),
    });
    if style_lower::style_tree_has_open_value(&style_only) {
        return None;
    }

    // Resolved as plain style props — the recipe half stays on the element.
    let style_jsx = ExtractedJsx {
        kind: JsxKind::Component,
        data: project_literal(&style_only).unwrap_or_else(|| Literal::Object(Vec::new())),
        style: Some(style_only.clone()),
        ..jsx.clone()
    };
    let class_name = plan_class_name(
        system,
        source,
        &style_jsx,
        parsed.existing_class_name(class_attr),
        helper_cx,
        pattern_transform,
    )?;

    let header = opening_tag_header_span(jsx)?;
    let mut out = String::from("<");
    out.push_str(super::resolve::span_slice(source, header)?);
    let mut preserved = style_lower::preserved_source_spans(&style_only);
    preserved.push(header);

    for attr in &parsed.attributes {
        if folds(attr) || attr.name.as_deref() == Some(class_attr) {
            continue;
        }
        out.push(' ');
        out.push_str(&attr.raw);
        preserved.push(attr.span);
    }

    out.push(' ');
    out.push_str(&class_name.attribute);
    out.push_str(if parsed.self_closing { " />" } else { ">" });

    Some(Rewrite {
        start: jsx.span.start,
        end: jsx.span.end,
        content: out,
        preserved,
        helper: TransformHelperFacts {
            needs_cx: class_name.needs_cx,
            ..TransformHelperFacts::none()
        },
    })
}

/// Precompute the static half of a `styled.*` element that also carries an
/// opaque spread such as `{...props}`.
///
/// The factory and the spread stay, so style-prop splitting and DOM filtering
/// still happen at runtime for whatever the spread turns out to hold. Every
/// style source the transform *can* see collapses into one `className`, which
/// the factory then merges after the spread's own styles — the same precedence
/// JSX gives them today, since a later attribute overwrites a spread's key.
fn partial_fold_rewrite(
    system: &System,
    source: &str,
    jsx: &ExtractedJsx,
    parsed: &ParsedOpeningElement,
    helper_cx: HelperCxMode,
    pattern_transform: Option<&mut PatternTransformFn<'_>>,
) -> Option<Rewrite> {
    let solid_class = system.jsx_framework() == Some(&JsxFramework::SolidV2);
    if jsx.kind != JsxKind::Factory
        || jsx.source.styled_base
        || (!solid_class && helper_cx == HelperCxMode::False)
    {
        return None;
    }
    let extractor = system.extractor_config();
    let class_attr = extractor.class_attribute;
    if parsed
        .attributes
        .iter()
        .any(|attr| attr.name.as_deref() == Some(class_attr))
    {
        return None;
    }

    let StyleTree::Object(object) = jsx.style.as_ref()? else {
        return None;
    };
    let [
        StyleSpread::Open {
            span: open_span, ..
        },
    ] = object.spreads.as_slice()
    else {
        return None;
    };
    let opaque = opaque_spread_binding(parsed, &extractor.jsx, &jsx.name, class_attr, *open_span)?;

    // Static entries only dominate the spread because they merge after it, so
    // there is nothing to precompute if the spread has no static half.
    let folded = StyleTree::Object(StyleObject {
        entries: object.entries.clone(),
        spreads: Vec::new(),
    });
    if object.entries.is_empty() || style_lower::style_tree_has_open_value(&folded) {
        return None;
    }

    let folded_jsx = ExtractedJsx {
        data: project_literal(&folded).unwrap_or_else(|| Literal::Object(Vec::new())),
        style: Some(folded.clone()),
        ..jsx.clone()
    };
    let class_name = plan_class_name(
        system,
        source,
        &folded_jsx,
        parsed.existing_class_name(class_attr),
        helper_cx,
        pattern_transform,
    )?;

    let header = opening_tag_header_span(jsx)?;
    let mut out = String::from("<");
    out.push_str(super::resolve::span_slice(source, header)?);
    let mut preserved = style_lower::preserved_source_spans(&folded);
    preserved.push(header);

    for attr in &parsed.attributes {
        if attr.span != opaque.span
            && folds_into_class_name(attr, &extractor.jsx, &jsx.name, class_attr)
        {
            continue;
        }
        out.push(' ');
        out.push_str(&attr.raw);
        preserved.push(attr.span);
    }

    // `{...props}` with a nullish value is a legal no-op in JSX, so the class
    // read has to tolerate one.
    let helper = if solid_class {
        let _ = write!(
            out,
            " {class_attr}={{[{}?.{class_attr}, {}]}}",
            opaque.identifier, class_name.expression
        );
        TransformHelperFacts::none()
    } else {
        let _ = write!(
            out,
            " {class_attr}={{{CX_HELPER_LOCAL}({}, {}?.{class_attr})}}",
            class_name.expression, opaque.identifier
        );
        TransformHelperFacts::cx()
    };
    out.push_str(if parsed.self_closing { " />" } else { ">" });

    Some(Rewrite {
        start: jsx.span.start,
        end: jsx.span.end,
        content: out,
        preserved,
        helper,
    })
}

struct OpaqueSpread<'a> {
    span: Span,
    identifier: &'a str,
}

/// The source spread that produced `open_span`, when the fold can reason about
/// it: a bare identifier (so re-reading `.className` is free of side effects)
/// that no other style source precedes.
fn opaque_spread_binding<'a>(
    parsed: &'a ParsedOpeningElement,
    jsx_config: &JsxExtractionConfig,
    tag_name: &str,
    class_attr: &str,
    open_span: Span,
) -> Option<OpaqueSpread<'a>> {
    let mut opaque: Option<OpaqueSpread<'a>> = None;
    for attr in &parsed.attributes {
        let expression = attr.spread_expression.as_ref();
        if expression.is_some_and(|expression| expression.facts.span == open_span) {
            if opaque.is_some() {
                return None;
            }
            opaque = Some(OpaqueSpread {
                span: attr.span,
                identifier: expression?.facts.identifier.as_deref()?,
            });
            continue;
        }
        // A style source ahead of the spread would lose to it at runtime but
        // win in the precomputed class string.
        if opaque.is_none() && folds_into_class_name(attr, jsx_config, tag_name, class_attr) {
            return None;
        }
    }
    opaque
}

/// Whether the partial fold absorbs this attribute into the class name.
fn folds_into_class_name(
    attr: &ParsedAttribute,
    jsx_config: &JsxExtractionConfig,
    tag_name: &str,
    class_attr: &str,
) -> bool {
    if attr.is_spread() {
        return true;
    }
    let Some(name) = attr.name.as_deref() else {
        return false;
    };
    name != class_attr
        && !should_skip_style_prop(name)
        && jsx_config.should_extract_prop(tag_name, name)
}

/// Span covering the opening tag name through any generic type arguments,
/// e.g. `Button<Item>` or `Tabs.Root<TabItem, string>`.
fn opening_tag_header_span(jsx: &ExtractedJsx) -> Option<Span> {
    let tag = jsx.source.tag_name_span?;
    let end = jsx
        .source
        .type_arguments_span
        .map_or(tag.end, |type_arguments| type_arguments.end);
    (end > tag.start).then_some(Span {
        start: tag.start,
        end,
    })
}

/// `<tag<T> …attrs className=…>` — the JSX spelling of the selected slots.
fn print_opening_element(
    tag: &ElementTag,
    type_arguments: Option<&str>,
    parsed: &ParsedOpeningElement,
    selected: &SelectedSlots,
    class_name: &helper::ClassNamePrint,
) -> String {
    let mut out = String::from("<");
    out.push_str(tag.opening_name());
    if let Some(type_arguments) = type_arguments {
        out.push_str(type_arguments);
    }
    for part in &selected.parts {
        out.push(' ');
        out.push_str(part);
    }
    if !selected.embedded_class {
        out.push(' ');
        out.push_str(&class_name.attribute);
    }
    out.push_str(if parsed.self_closing { " />" } else { ">" });
    out
}

fn closing_tag_rewrite(jsx: &ExtractedJsx, tag: &ElementTag) -> Option<Rewrite> {
    let closing = jsx.closing_span?;
    Some(Rewrite::replace(
        closing,
        format!("</{}>", tag.opening_name()),
    ))
}
