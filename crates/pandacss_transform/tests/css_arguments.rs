//! Multi-argument `css()` calls and constant ternaries in the source transform.

use insta::assert_snapshot;
use pandacss_project::Project;
use pandacss_system::System;
use pandacss_transform::{TransformOptions, TransformOutput, transform_source};
use serde_json::json;

use crate::common::{create_config, transform, transform_with_shorthands};

fn project_with_config(overrides: serde_json::Value) -> Project {
    Project::new(System::new(create_config(overrides)).expect("config"))
}

fn transform_css(source: &str) -> TransformOutput {
    let project = project_with_config(json!({
        "utilities": {
            "color": { "className": "c" },
            "padding": { "className": "p" },
            "width": { "className": "w" }
        }
    }));
    transform_source(
        project.system(),
        "file.ts",
        source,
        &TransformOptions::default(),
    )
}

#[test]
fn dynamic_prop_in_the_last_css_argument_stays_in_a_runtime_call() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css({ color: 'red' }, { width: props.width, padding: '4px' });",
    );
    assert!(output.changed, "{}", output.code);
    assert_snapshot!(output.code, @r#"
    import { cx as __pcx } from '@pandacss-internal/css';
    import { css } from '@panda/css'; export const cls = __pcx("c_red p_4px", css({ width: props.width }));
    "#);
}

#[test]
fn dynamic_prop_in_the_first_css_argument_stays_in_a_runtime_call() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css({ width: props.width }, { color: 'red' });",
    );
    assert!(output.changed, "{}", output.code);
    assert_snapshot!(output.code, @r#"
    import { cx as __pcx } from '@pandacss-internal/css';
    import { css } from '@panda/css'; export const cls = __pcx("c_red", css({ width: props.width }));
    "#);
}

#[test]
fn identical_ternary_arms_still_evaluate_a_member_test() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css({ color: state.ready ? 'red' : 'red', padding: other.ready ? '4px' : '4px' });",
    );
    assert!(output.changed);
    assert_snapshot!(output.code, @r#" export const cls = (state.ready ? "c_red" : "c_red") + " " + (other.ready ? "p_4px" : "p_4px");"#);
}

#[test]
fn identical_ternary_arms_still_evaluate_a_call_test() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css({ color: readReady() ? 'red' : 'red', padding: other.ready ? '4px' : '4px' });",
    );
    assert!(output.changed);
    assert_snapshot!(output.code, @r#" export const cls = (readReady() ? "c_red" : "c_red") + " " + (other.ready ? "p_4px" : "p_4px");"#);
}

#[test]
fn identical_ternary_arms_still_evaluate_an_undeclared_identifier_test() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css({ color: missing ? 'red' : 'red', padding: other.ready ? '4px' : '4px' });",
    );
    assert!(output.changed);
    assert_snapshot!(output.code, @r#" export const cls = (missing ? "c_red" : "c_red") + " " + (other.ready ? "p_4px" : "p_4px");"#);
}

#[test]
fn identical_ternary_arms_still_evaluate_a_negated_test() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css({ color: !state.ready ? 'red' : 'red', padding: other.ready ? '4px' : '4px' });",
    );
    assert!(output.changed);
    assert_snapshot!(output.code, @r#" export const cls = (!state.ready ? "c_red" : "c_red") + " " + (other.ready ? "p_4px" : "p_4px");"#);
}

#[test]
fn conditional_first_css_argument_lowers_with_the_static_second_argument() {
    let output = transform_css(
        "import { css } from '@panda/css'; const cls = css({color: state.ready ? 'red' : 'blue'}, {padding: '4px'});",
    );
    assert!(output.changed);
    assert_eq!(
        output.code.trim(),
        "const cls = (state.ready ? \"c_red\" : \"c_blue\") + \" \" + \"p_4px\";"
    );
}

#[test]
fn later_css_argument_replaces_a_responsive_value() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css(a && { padding: { md: '2px' } }, b && { padding: '3px' });",
    );
    assert_snapshot!(output.code, @r#" export const cls = a ? (b ? "p_3px" : "md:p_2px") : b ? "p_3px" : "";"#);
}

#[test]
fn branches_with_different_keys_stay_independent_of_their_siblings() {
    let output = transform_css(
        "import { css } from '@panda/css'; export const cls = css({ _hover: a ? { color: 'red' } : { width: '1px' } }, b && { _hover: { padding: '3px' } });",
    );
    assert_snapshot!(output.code, @r#" export const cls = (a ? "hover:c_red" : "hover:w_1px") + (b ? " hover:p_3px" : "");"#);
}

// https://github.com/chakra-ui/panda/issues/4219
#[test]
fn a_nullish_value_keeps_the_earlier_style() {
    for (call, expected) in [
        (
            "css({ color: 'red' }, { color: undefined })",
            r#""color_red""#,
        ),
        ("css({ color: 'red' }, { color: null })", r#""color_red""#),
        (
            "css([{ color: 'red' }, { color: undefined }])",
            r#""color_red""#,
        ),
        (
            "css({ color: 'red' }, { color: on ? 'green' : undefined })",
            r#"on ? "color_green" : "color_red""#,
        ),
        (
            "css({ _hover: { color: 'red' } }, { _hover: { color: undefined } })",
            r#""hover:color_red""#,
        ),
        (
            "css({ _hover: { color: 'red' } }, { _hover: undefined })",
            r#""hover:color_red""#,
        ),
        (
            "css.raw({ color: 'red' }, { color: undefined })",
            r#"{"color":"red"}"#,
        ),
        // A JS spread overwrites the key before Panda sees it.
        ("css({ color: 'red', ...{ color: undefined } })", r#""""#),
    ] {
        let output = transform(
            "file.ts",
            &format!("import {{ css }} from '@panda/css';\nexport const cls = {call};"),
        );
        assert_eq!(
            output.code,
            format!("export const cls = {expected};"),
            "{call}"
        );
    }
}

// `css.raw` merges with the config's shorthands and breakpoints, so the outer call
// can't fold around more than one contributing argument.
#[test]
fn nested_css_raw_with_several_styles_stays_at_runtime() {
    for (call, expected) in [
        (
            "css(css.raw({ color: 'red' }, { color: 'blue' }))",
            r#"css({"color":"blue"})"#,
        ),
        (
            "css({ _hover: css.raw({ color: 'red' }, { padding: '4px' }) })",
            r#"css({ _hover: {"color":"red","padding":"4px"} })"#,
        ),
        (
            "css(css.raw({ color: 'red' }, props.styles))",
            "css(css.raw({ color: 'red' }, props.styles))",
        ),
        (
            "css({ _hover: css.raw([{ color: 'red' }, { color: 'blue' }]) })",
            "css({ _hover: css.raw([{ color: 'red' }, { color: 'blue' }]) })",
        ),
    ] {
        let output = transform(
            "file.ts",
            &format!("import {{ css }} from '@panda/css';\nexport const cls = {call};"),
        );
        assert_eq!(
            output.code,
            format!("import {{ css }} from '@panda/css';\nexport const cls = {expected};"),
            "{call}"
        );
    }
}

#[test]
fn nested_css_raw_with_one_contributing_style_folds() {
    for call in [
        "css(css.raw({ color: 'red' }, undefined))",
        "css(css.raw(null, { color: 'red' }, {}))",
        "css(css.raw(false, { color: 'red' }))",
    ] {
        let output = transform(
            "file.ts",
            &format!("import {{ css }} from '@panda/css';\nexport const cls = {call};"),
        );
        assert_eq!(output.code, r#"export const cls = "color_red";"#, "{call}");
    }
}

#[test]
fn a_static_alias_of_a_conditional_property_stays_at_runtime() {
    for call in [
        "css({ backgroundColor: on ? 'green' : undefined, bg: 'red' })",
        "css({ backgroundColor: on && 'green', bg: 'red' })",
        "css({ backgroundColor: [on ? 'green' : 'blue'], bg: { md: 'red' } })",
        "css({ bg: 'red', backgroundColor: on ? 'green' : undefined, ...(b && { color: 'blue' }) })",
        "css({ _hover: { backgroundColor: on ? 'green' : 'blue', bg: 'red' } })",
        "css({ color: 'red' }, { backgroundColor: on ? 'green' : 'blue', bg: 'red' })",
        "css({ ...(on && { backgroundColor: 'green' }), bg: 'red' })",
    ] {
        let source = format!("import {{ css }} from '@panda/css';\nexport const cls = {call};");
        let output = transform_with_shorthands("file.ts", &source);
        assert!(!output.changed, "{}", output.code);
    }
}

#[test]
fn css_raw_with_a_runtime_value_keeps_the_call() {
    for call in [
        "css.raw({ color: 'red' }, on && { padding: '4px' })",
        "css.raw({ color: 'red' }, { ...(on && { padding: '4px' }) })",
        "css.raw({ color: 'red' }, { padding: size || '4px' })",
        "css.raw({ color: 'red' }, { padding: on && '4px' })",
    ] {
        let source = format!("import {{ css }} from '@panda/css';\nexport const styles = {call};");
        let output = transform("file.ts", &source);
        assert!(!output.changed, "{}", output.code);
    }
}
