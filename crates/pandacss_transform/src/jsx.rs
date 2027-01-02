//! JSX opening-element and React runtime call rewrites.

use pandacss_extractor::{ExtractedJsx, JsxSourceKind};

use pandacss_system::PatternTransformFn;
use pandacss_system::System;

use super::jsx_element;
use super::jsx_runtime;
use super::jsx_shared::has_forwarded_css_prop;
use super::plan::{HelperCxMode, Rewrite};

/// Rewrite one extracted JSX site (opening element or runtime call).
#[must_use]
pub(crate) fn rewrites_for_jsx_element(
    system: &System,
    source: &str,
    jsx: &ExtractedJsx,
    helper_cx: HelperCxMode,
    pattern_transform: Option<&mut PatternTransformFn<'_>>,
) -> Vec<Rewrite> {
    // A name-only match (`jsxStyleProps`, or a lib component colliding with a
    // pattern name) is extracted for CSS but left alone: rewriting it would
    // replace a user's component with a `div`.
    if !jsx.panda_owned {
        return Vec::new();
    }
    // `inputCss` styles a part inside the component, so it has to arrive as a prop.
    if has_forwarded_css_prop(jsx) {
        return Vec::new();
    }

    match jsx.source.kind {
        JsxSourceKind::Element | JsxSourceKind::FrameworkTemplate => {
            jsx_element::rewrites_for_jsx_opening_element(
                system,
                source,
                jsx,
                helper_cx,
                pattern_transform,
            )
        }
        JsxSourceKind::RuntimeCall => jsx_runtime::rewrites_for_jsx_runtime_call(
            system,
            source,
            jsx,
            helper_cx,
            pattern_transform,
        ),
    }
}
