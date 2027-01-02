//! Host-neutral source transforms for Panda CSS.
//!
//! Static `css({...})`, pattern/recipe, and JSX sites compile to class string
//! literals where safe. Reads only the compiled [`System`], so hosts can transform
//! without a mutable project; class names come from the same `System` helpers
//! extraction uses.

mod apply;
mod css_keys;
mod css_partial;
mod diagnostics;
mod helper;
mod imports;
mod js;
mod jsx;
mod jsx_element;
mod jsx_parse;
mod jsx_runtime;
mod jsx_shared;
mod jsx_skip;
mod plan;
mod recipe_inline;
mod recipe_layers;
mod resolve;
mod style_lower;

use pandacss_extractor::extract_transform_with_raw_resolvers;
use pandacss_literal::Literal;

use pandacss_system::{ParseTransforms, System};

pub use helper::{
    CSS_HELPER_LOCAL, CX_HELPER_LOCAL, CX_HELPER_MODULE, INTERNAL_CSS_MODULE, MEMO_HELPER_LOCAL,
    RECIPE_HELPER_LOCAL, inject_cx_import, inject_internal_css_import,
    inject_internal_css_import_at, sync_internal_css_import,
};
pub use plan::{
    HelperCxMode, TransformHelperFacts, TransformMode, TransformOptions, TransformOutput,
    TransformTargets,
};

/// Rewrite one source file with `system` (`ParseTransforms` empty).
#[must_use]
pub fn transform_source(
    system: &System,
    path: &str,
    source: &str,
    options: &TransformOptions,
) -> TransformOutput {
    transform_source_with(system, path, source, options, ParseTransforms::default())
}

/// Rewrite one source file, applying the same callback bag as
/// `Project::parse_file_with` (especially `source` + `pattern`).
#[must_use]
pub fn transform_source_with(
    system: &System,
    path: &str,
    source: &str,
    options: &TransformOptions,
    mut transforms: ParseTransforms<'_>,
) -> TransformOutput {
    let span = tracing::trace_span!(
        target: "transform",
        "transform_source",
        path = path,
        source_len = source.len(),
        changed = tracing::field::Empty,
        bailed = tracing::field::Empty,
        rewrites = tracing::field::Empty,
    );
    let _entered = span.enter();

    let transformed_source;
    let source = match transforms.source {
        Some(transform) => match transform(path, source) {
            Ok(Some(next)) => {
                transformed_source = next;
                transformed_source.as_str()
            }
            Ok(None) => source,
            Err(diagnostic) => {
                return TransformOutput {
                    code: source.to_owned(),
                    map: None,
                    changed: false,
                    bailed: true,
                    diagnostics: vec![diagnostic],
                    dependencies: Vec::new(),
                    helper: TransformHelperFacts::default(),
                };
            }
        },
        None => source,
    };

    // MDX support is extraction-only; leave its source unchanged.
    if std::path::Path::new(path)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mdx"))
    {
        return TransformOutput {
            code: source.to_owned(),
            map: None,
            changed: false,
            bailed: true,
            diagnostics: Vec::new(),
            dependencies: Vec::new(),
            helper: TransformHelperFacts::default(),
        };
    }

    let extracted = {
        let _span = tracing::trace_span!(target: "transform", "transform_extract").entered();
        // Plan-time pattern rewrites swallow callback errors too; the parser reports them.
        let mut resolve_pattern_raw = |name: &str, props: &Literal| {
            let resolved = system.pattern_styles(name, props, transforms.pattern.as_deref_mut());
            Ok(resolved.ok().flatten().map(|resolved| resolved.styles))
        };
        let mut resolve_recipe_raw = |factory: &str, definition: &Literal, props: &Literal| {
            pandacss_system::resolve_inline_recipe_raw(system, factory, definition, props)
        };
        extract_transform_with_raw_resolvers(
            source,
            path,
            system.extractor_config(),
            &mut resolve_pattern_raw,
            &mut resolve_recipe_raw,
        )
    };
    let plan = {
        let _span = tracing::trace_span!(target: "transform", "transform_plan").entered();
        plan::build_plan(system, source, &extracted, options, transforms.pattern)
    };
    let nested_diagnostics = diagnostics::nested_property_diagnostics(
        system,
        source,
        path,
        &extracted,
        &options.targets,
        &plan.rewrites,
    );
    let mut diagnostics = extracted.diagnostics;
    diagnostics.extend(nested_diagnostics);
    diagnostics.extend(
        plan.hashed_recipe
            .map(|span| hashed_recipe_warning(path, span)),
    );

    let (code, map) = {
        let _span = tracing::trace_span!(target: "transform", "transform_print").entered();
        let edits = apply::build_transform_edits(system, path, source, &plan, options.helper_cx);
        apply::apply_edits(source, path, &edits)
    };
    let changed = code != source;
    span.record("changed", changed);
    span.record("bailed", plan.bailed);
    span.record("rewrites", plan.rewrites.len());
    // No edits landed: report an unchanged source regardless of what
    // `apply_edits` returned for the map.
    let map = changed.then_some(map).flatten();

    TransformOutput {
        code,
        map,
        changed,
        bailed: plan.bailed,
        diagnostics,
        dependencies: plan.dependencies,
        helper: plan.helper,
    }
}

fn hashed_recipe_warning(path: &str, span: pandacss_shared::Span) -> pandacss_shared::Diagnostic {
    pandacss_shared::Diagnostic::warning(
        pandacss_shared::diagnostic_codes::TRANSFORM_HASHED_RECIPE_SKIPPED,
        "Class names are hashed, so `cva` and `sva` recipes in this file weren't transformed and run at runtime instead. Other styles may not transform as expected either.",
    )
    .with_file(path)
    .with_span(span)
}
