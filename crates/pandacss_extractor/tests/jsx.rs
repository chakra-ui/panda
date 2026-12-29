use indoc::indoc;
use insta::assert_yaml_snapshot;

use crate::common::{jsx_config, jsx_kind_config, panda_config};
use pandacss_extractor::{
    ExtractUsage, ExtractedJsx, ExtractedJsxResult, ImportSpecifierKind, JsxExtractionConfig,
    JsxKind, JsxStyleProps, MatchCategory, MatchedImport, extract as extract_usage, extract_jsx,
};
use serde_json::{Value, json};

fn styled(alias: &str) -> MatchedImport {
    MatchedImport {
        category: MatchCategory::Jsx,
        module: "@panda/jsx".into(),
        name: "styled".into(),
        alias: alias.into(),
        kind: ImportSpecifierKind::Named,
    }
}

fn jsx_component(name: &str) -> MatchedImport {
    MatchedImport {
        category: MatchCategory::Jsx,
        module: "@panda/jsx".into(),
        name: name.into(),
        alias: name.into(),
        kind: ImportSpecifierKind::Named,
    }
}

fn namespace_jsx(alias: &str) -> MatchedImport {
    MatchedImport {
        category: MatchCategory::Jsx,
        module: "@panda/jsx".into(),
        name: "*".into(),
        alias: alias.into(),
        kind: ImportSpecifierKind::Namespace,
    }
}

fn extract(source: &str, matched: &[MatchedImport]) -> ExtractedJsxResult {
    extract_jsx(
        source,
        "fixture.tsx",
        matched,
        &jsx_config(["styled", "Box", "Stack", "Grid"]).with_jsx_framework(true),
    )
}

fn extract_with_jsx_config(
    source: &str,
    matched: &[MatchedImport],
    jsx: JsxExtractionConfig,
) -> ExtractedJsxResult {
    extract_jsx(
        source,
        "fixture.tsx",
        matched,
        &jsx_config(["styled", "Box", "Stack", "Grid"])
            .with_jsx(jsx)
            .with_jsx_framework(true),
    )
}

fn extract_react_runtime(source: &str) -> ExtractUsage {
    extract_usage(
        source,
        "fixture.tsx",
        &panda_config().with_jsx_framework(true),
    )
}

fn jsx_data_for(items: &[ExtractedJsx], name: &str) -> Vec<Value> {
    items
        .iter()
        .filter(|item| item.name == name)
        .map(|item| item.data.to_json())
        .collect()
}

fn jsx_name_data(items: &[ExtractedJsx]) -> Vec<Value> {
    items
        .iter()
        .map(|item| json!({ "name": item.name, "data": item.data.to_json() }))
        .collect()
}

#[test]
fn lowercase_html_tags_are_ignored() {
    assert_yaml_snapshot!(extract("<div color='red' />", &[styled("styled")]), @"
    jsx: []
    diagnostics: []
    ");
}

#[test]
fn implicit_uppercase_component_extracts_valid_style_props() {
    let mut jsx = JsxExtractionConfig::default();
    jsx.valid_style_props.insert("color".into());

    let result = extract_with_jsx_config("<Panel color='red' madeUp='ignored' />", &[], jsx);

    assert!(result.diagnostics.is_empty());
    assert_eq!(result.jsx.len(), 1);
    assert_eq!(result.jsx[0].name, "Panel");
    assert_eq!(result.jsx[0].data.to_json(), json!({ "color": "red" }));
}

#[test]
fn data_props_on_components_panda_does_not_own_are_not_extracted() {
    let mut jsx = JsxExtractionConfig::default();
    jsx.valid_style_props.insert("columns".into());
    jsx.valid_style_props.insert("right".into());
    jsx.condition_names.insert("md".into());

    let source = indoc! {r"
        import { jsx } from 'react/jsx-runtime';
        const COLS = [{ header: 'Name' }];
        const a = <DataTable columns={COLS} right={{ base: '1px', md: '2px' }} />;
        const b = jsx(DataTable, { columns: COLS });
    "};
    let result = extract_with_jsx_config(source, &[], jsx);

    assert_eq!(result.jsx.len(), 1);
    assert_eq!(
        result.jsx[0].data.to_json(),
        json!({ "right": { "base": "1px", "md": "2px" } })
    );
}

#[test]
fn compiled_react_runtime_css_prop_extracts_inline_identifier_and_spread_values() {
    let source = indoc! {r"
        import { Fragment, jsx, jsxs } from 'react/jsx-runtime';
        import { css } from '@panda/css';

        const styles = css.raw({
          color: 'white',
          backgroundColor: 'AntiqueWhite',
        });

        const spreadStyles = css.raw({
          color: 'white',
          backgroundColor: 'SteelBlue',
        });

        export const CustomComponent = () => {
          return jsxs(Fragment, {
            children: [
              jsx(Box, {
                css: {
                  color: 'black',
                  backgroundColor: 'RebeccaPurple',
                },
                children: 'Box',
              }),
              jsx(Box, {
                css: styles,
                children: 'Box',
              }),
              jsx(Box, {
                css: {
                  ...spreadStyles,
                },
                children: 'Box',
              }),
            ],
          });
        };
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "Box"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    - css:
        color: white
        backgroundColor: AntiqueWhite
    - css:
        color: white
        backgroundColor: SteelBlue
    "#);
}

#[test]
fn compiled_react_runtime_namespace_and_classic_create_element_extract_css_prop() {
    let source = indoc! {r"
        import * as jsxRuntime from 'react/jsx-runtime';
        import React from 'react';
        import * as ReactNamespace from 'react';

        jsxRuntime.jsx(Box, {
          css: { color: 'red' },
          children: 'Box',
        });

        React.createElement(Box, {
          css: { color: 'blue' },
          children: 'Box',
        });

        ReactNamespace.createElement(Box, {
          css: { color: 'green' },
          children: 'Box',
        });
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "Box"), @r#"
    - css:
        color: red
    - css:
        color: blue
    - css:
        color: green
    "#);
}

#[test]
fn compiled_react_runtime_supports_classic_cjs_react_create_element() {
    let source = indoc! {r"
        var React = require('react');

        React.createElement(Box, {
          css: { color: 'blue' },
          children: 'Box',
        });
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "Box"), @r#"
    - css:
        color: blue
    "#);
}

#[test]
fn compiled_react_runtime_emits_empty_for_matched_component_with_dynamic_props() {
    let source = indoc! {r"
        import { jsx } from 'react/jsx-runtime';
        import { Box, styled } from '@panda/jsx';

        jsx(Box, { css: cssProp, children });
        jsx(styled.div, { children, ref });
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_name_data(&result.jsx), @r#"
    - name: Box
      data: {}
    - name: styled.div
      data: {}
    "#);
}

#[test]
fn compiled_react_runtime_ignores_unrelated_jsx_member_calls() {
    let source = indoc! {r"
        someLibrary.jsx(Box, {
          css: { color: 'red' },
          children: 'Box',
        });
    "};

    let result = extract_react_runtime(source);

    assert!(result.jsx.is_empty());
}

#[test]
fn compiled_react_runtime_namespace_import_extracts_css_prop() {
    let source = indoc! {r"
        import * as jsxRuntime from 'react/jsx-runtime';

        const sharedStyles = {
          color: 'white',
          backgroundColor: 'SteelBlue',
        };

        export const App = () => {
          return jsxRuntime.jsxs(jsxRuntime.Fragment, {
            children: [
              jsxRuntime.jsx(ColorBox, {
                css: {
                  color: 'black',
                  backgroundColor: 'RebeccaPurple',
                },
                children: 'Inline',
              }),
              jsxRuntime.jsx(ColorBox, {
                css: {
                  ...sharedStyles,
                },
                children: 'Spread',
              }),
            ],
          });
        };
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "ColorBox"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    - css:
        color: white
        backgroundColor: SteelBlue
    "#);
}

#[test]
fn compiled_react_runtime_sequence_expression_calls_extract_css_prop() {
    let source = indoc! {r"
        import * as import_jsx_runtime from 'react/jsx-runtime';

        const sharedStyles = {
          color: 'white',
          backgroundColor: 'SteelBlue',
        };

        export const App = () => {
          return (0, import_jsx_runtime.jsxs)(import_jsx_runtime.Fragment, {
            children: [
              (0, import_jsx_runtime.jsx)(ColorBox, {
                css: {
                  color: 'black',
                  backgroundColor: 'RebeccaPurple',
                },
                children: 'Inline',
              }),
              (0, import_jsx_runtime.jsx)(ColorBox, {
                css: {
                  ...sharedStyles,
                },
                children: 'Spread',
              }),
            ],
          });
        };
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "ColorBox"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    - css:
        color: white
        backgroundColor: SteelBlue
    "#);
}

#[test]
fn compiled_react_runtime_babel_aliased_calls_extract_css_prop() {
    let source = indoc! {r"
        import { jsx as _jsx, Fragment as _Fragment, jsxs as _jsxs } from 'react/jsx-runtime';

        const sharedStyles = {
          color: 'white',
          backgroundColor: 'SteelBlue',
        };

        export const App = () => {
          return _jsxs(_Fragment, {
            children: [
              _jsx(ColorBox, {
                css: {
                  color: 'black',
                  backgroundColor: 'RebeccaPurple',
                },
                children: 'Inline',
              }),
              _jsx(ColorBox, {
                css: {
                  ...sharedStyles,
                },
                children: 'Spread',
              }),
            ],
          });
        };
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "ColorBox"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    - css:
        color: white
        backgroundColor: SteelBlue
    "#);
}

#[test]
fn vite_bundled_react_runtime_extracts_css_prop() {
    let source = indoc! {r"
        var jsxRuntimeExports = requireJsxRuntime();

        const sharedStyles = {
          color: 'white',
          backgroundColor: 'SteelBlue',
        };

        const App = () => {
          return jsxRuntimeExports.jsxs(jsxRuntimeExports.Fragment, {
            children: [
              jsxRuntimeExports.jsx(ColorBox, {
                css: {
                  color: 'black',
                  backgroundColor: 'RebeccaPurple',
                },
                children: 'Inline',
              }),
              jsxRuntimeExports.jsx(ColorBox, {
                css: {
                  ...sharedStyles,
                },
                children: 'Spread',
              }),
            ],
          });
        };
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "ColorBox"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    - css:
        color: white
        backgroundColor: SteelBlue
    "#);
}

#[test]
fn webpack_bundled_react_runtime_extracts_css_prop() {
    let source = indoc! {r"
        var jsx_runtime = __webpack_require__(848);

        const sharedStyles = {
          color: 'white',
          backgroundColor: 'SteelBlue',
        };

        const App = () => {
          return (0, jsx_runtime.jsxs)(jsx_runtime.Fragment, {
            children: [
              (0, jsx_runtime.jsx)(ColorBox, {
                css: {
                  color: 'black',
                  backgroundColor: 'RebeccaPurple',
                },
                children: 'Inline',
              }),
              (0, jsx_runtime.jsx)(ColorBox, {
                css: {
                  ...sharedStyles,
                },
                children: 'Spread',
              }),
            ],
          });
        };
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "ColorBox"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    - css:
        color: white
        backgroundColor: SteelBlue
    "#);
}

#[test]
fn parcel_bundled_react_runtime_extracts_css_prop() {
    let source = indoc! {r"
        var parcelJsxExports = parcelRequire('1jDou');

        const sharedStyles = {
          color: 'white',
          backgroundColor: 'SteelBlue',
        };

        const App = () => {
          return (0, parcelJsxExports.jsxs)((0, parcelJsxExports.Fragment), {
            children: [
              (0, parcelJsxExports.jsx)(ColorBox, {
                css: {
                  color: 'black',
                  backgroundColor: 'RebeccaPurple',
                },
                children: 'Inline',
              }),
              (0, parcelJsxExports.jsx)(ColorBox, {
                css: {
                  ...sharedStyles,
                },
                children: 'Spread',
              }),
            ],
          });
        };
    "};

    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "ColorBox"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    - css:
        color: white
        backgroundColor: SteelBlue
    "#);
}

#[test]
fn compiled_react_runtime_supports_legacy_jsx_dev_runtime() {
    let source = indoc! {r#"
        import { jsxDEV } from 'react/jsx-dev-runtime';

        export const App = () =>
          jsxDEV(Box, {
            css: {
              color: 'black',
              backgroundColor: 'RebeccaPurple',
            },
          }, undefined, false, { fileName: "test.tsx", lineNumber: 1, columnNumber: 1 }, this);
    "#};
    let result = extract_react_runtime(source);

    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "Box"), @r#"
    - css:
        color: black
        backgroundColor: RebeccaPurple
    "#);
}

#[test]
fn implicit_uppercase_component_without_style_props_is_ignored() {
    let mut jsx = JsxExtractionConfig::default();
    jsx.valid_style_props.insert("color".into());

    let result = extract_with_jsx_config("<Panel madeUp='ignored' />", &[], jsx);

    assert!(result.jsx.is_empty());
}

#[test]
fn implicit_uppercase_component_follows_minimal_style_prop_mode() {
    let result = extract_with_jsx_config(
        "<Panel color='red' css={{ bg: 'red.200' }} borderCss={{ width: '1px' }} />",
        &[],
        JsxExtractionConfig {
            style_props: JsxStyleProps::Minimal,
            ..Default::default()
        },
    );

    assert!(result.diagnostics.is_empty());
    assert_eq!(result.jsx.len(), 1);
    assert_eq!(
        result.jsx[0].data.to_json(),
        json!({
            "css": { "bg": "red.200" },
            "borderCss": { "width": "1px" }
        })
    );
}

#[test]
fn local_factory_alias_extracts_by_uppercase_component_name() {
    let mut jsx = JsxExtractionConfig::default();
    jsx.valid_style_props.insert("display".into());
    jsx.valid_style_props.insert("gap".into());

    let result = extract_with_jsx_config(
        "const JsxPanel = panda.div; const el = <JsxPanel display='grid' gap='4' />;",
        &[styled("panda")],
        jsx,
    );

    assert!(result.diagnostics.is_empty());
    assert_eq!(result.jsx.len(), 1);
    assert_eq!(result.jsx[0].name, "JsxPanel");
    assert_eq!(
        result.jsx[0].data.to_json(),
        json!({ "display": "grid", "gap": "4" })
    );
}

#[test]
fn named_component_with_string_attrs() {
    assert_yaml_snapshot!(
        extract("<Box color='red' fontSize='lg' />", &[jsx_component("Box")]),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: red
          fontSize: lg
        span:
          start: 0
          end: 33
    diagnostics: []
    ",
    );
}

#[test]
fn styled_factory_member() {
    assert_yaml_snapshot!(
        extract("<styled.div color='red' />", &[styled("styled")]),
        @"
    jsx:
      - category: jsx
        kind: factory
        name: styled.div
        alias: styled
        data:
          color: red
        span:
          start: 0
          end: 26
    diagnostics: []
    ",
    );
}

#[test]
fn styled_factory_with_multiple_attrs() {
    assert_yaml_snapshot!(
        extract(
            "<styled.button marginTop='40px' marginBottom='42px'>Click</styled.button>",
            &[styled("styled")],
        ),
        @"
    jsx:
      - category: jsx
        kind: factory
        name: styled.button
        alias: styled
        data:
          marginTop: 40px
          marginBottom: 42px
        span:
          start: 0
          end: 52
    diagnostics: []
    ",
    );
}

#[test]
fn configured_named_member_component_extracts() {
    let mut jsx = JsxExtractionConfig::default();
    jsx.component_names.insert("Tabs.Trigger".into());

    assert_yaml_snapshot!(
        extract_with_jsx_config(
            "<Tabs.Trigger value='button' color='red' />",
            &[jsx_component("Tabs")],
            jsx,
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Tabs.Trigger
        alias: Tabs
        data:
          value: button
          color: red
        span:
          start: 0
          end: 43
    diagnostics: []
    ",
    );
}

#[test]
fn expression_container_literal_values() {
    assert_yaml_snapshot!(
        extract(
            "<Box fontSize={42} disabled={true} count={null} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          fontSize: 42
          disabled: true
          count: ~
        span:
          start: 0
          end: 50
    diagnostics: []
    ",
    );
}

#[test]
fn boolean_shorthand_attribute() {
    assert_yaml_snapshot!(extract("<Box rounded />", &[jsx_component("Box")]), @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          rounded: true
        span:
          start: 0
          end: 15
    diagnostics: []
    ");
}

#[test]
fn object_value_attribute() {
    assert_yaml_snapshot!(
        extract(
            "<Box css={{ color: 'red', fontSize: 'lg' }} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          css:
            color: red
            fontSize: lg
        span:
          start: 0
          end: 46
    diagnostics: []
    ",
    );
}

#[test]
fn responsive_object_value() {
    assert_yaml_snapshot!(
        extract(
            "<Box mt={{ base: '4px', md: '8px' }} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          mt:
            base: 4px
            md: 8px
        span:
          start: 0
          end: 39
    diagnostics: []
    ",
    );
}

#[test]
fn non_literal_attribute_is_skipped() {
    assert_yaml_snapshot!(
        extract(
            "<Box color={dynamicColor} fontSize='lg' />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          fontSize: lg
        span:
          start: 0
          end: 42
    diagnostics: []
    ",
    );
}

#[test]
fn literal_object_spread_is_merged() {
    assert_yaml_snapshot!(
        extract(
            "<Box {...{ color: 'red', size: 'md' }} fontSize='lg' />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: red
          size: md
          fontSize: lg
        span:
          start: 0
          end: 55
    diagnostics: []
    ",
    );
}

#[test]
fn conditional_spread_unions_both_branches() {
    assert_yaml_snapshot!(
        extract(
            "<Box {...(cond ? { color: 'a' } : { color: 'b' })} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color:
            kind: conditional
            branches:
              - a
              - b
        span:
          start: 0
          end: 53
    diagnostics: []
    ",
    );
}

#[test]
fn conditional_spread_with_distinct_keys_merges_both() {
    assert_yaml_snapshot!(
        extract(
            "<Box {...(cond ? { color: 'a' } : { padding: 'b' })} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: a
          padding: b
        span:
          start: 0
          end: 55
    diagnostics: []
    ",
    );
}

#[test]
fn conditional_spread_colliding_with_explicit_prop_unions_all_order_independently() {
    // The explicit `color` comes *after* the spread, but its value still unions
    // with the branches rather than overwriting them.
    assert_yaml_snapshot!(
        extract(
            "<Box {...(cond ? { color: 'a' } : { color: 'b' })} color='c' />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color:
            kind: conditional
            branches:
              - c
              - a
              - b
        span:
          start: 0
          end: 63
    diagnostics: []
    ",
    );
}

#[test]
fn logical_spread_keeps_the_explicit_prop_it_may_override() {
    assert_yaml_snapshot!(
        extract(
            "<Box color='a' {...(cond && { color: 'b' })} />",
            &[jsx_component("Box")],
        )
        .jsx[0]
        .data,
        @"
    color:
      kind: conditional
      branches:
        - a
        - b
    ",
    );
}

#[test]
fn non_literal_spread_is_ignored() {
    assert_yaml_snapshot!(
        extract(
            "<Box {...rest} color='red' />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: red
        span:
          start: 0
          end: 29
    diagnostics: []
    ",
    );
}

#[test]
fn nested_jsx_elements() {
    assert_yaml_snapshot!(
        extract(
            indoc! {"
                <Box color='red'>
                    <styled.div color='blue' />
                </Box>
            "},
            &[styled("styled"), jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: red
        span:
          start: 0
          end: 17
      - category: jsx
        kind: factory
        name: styled.div
        alias: styled
        data:
          color: blue
        span:
          start: 22
          end: 49
    diagnostics: []
    ",
    );
}

#[test]
fn extracts_unmatched_uppercase_components_with_style_props() {
    assert_yaml_snapshot!(
        extract(
            "<><Box color='red' /><Unrelated color='blue' /></>",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: red
        span:
          start: 2
          end: 21
      - category: jsx
        kind: component
        name: Unrelated
        alias: Unrelated
        data:
          color: blue
        span:
          start: 21
          end: 47
    diagnostics: []
    ",
    );
}

// --- namespace and aliased imports ---

#[test]
fn namespace_jsx_import_extracts_styled_and_components() {
    assert_yaml_snapshot!(
        extract(
            indoc! {"
                <>
                  <JSX.styled.div color='red' />
                  <JSX.Stack color='blue' />
                  <JSX.Grid color='green' />
                </>
            "},
            &[namespace_jsx("JSX")],
        ),
        @"
    jsx:
      - category: jsx
        kind: factory
        name: styled.div
        alias: JSX
        data:
          color: red
        span:
          start: 5
          end: 35
      - category: jsx
        kind: component
        name: Stack
        alias: JSX
        data:
          color: blue
        span:
          start: 38
          end: 64
      - category: jsx
        kind: component
        name: Grid
        alias: JSX
        data:
          color: green
        span:
          start: 67
          end: 93
    diagnostics: []
    ",
    );
}

#[test]
fn aliased_styled_import_extracts_under_imported_name() {
    assert_yaml_snapshot!(
        extract(
            "<aliased.button marginTop='40px' marginBottom='42px' />",
            &[styled("aliased")],
        ),
        @"
    jsx:
      - category: jsx
        kind: factory
        name: styled.button
        alias: aliased
        data:
          marginTop: 40px
          marginBottom: 42px
        span:
          start: 0
          end: 55
    diagnostics: []
    ",
    );
}

#[test]
fn parse_error_surfaces_diagnostic() {
    let result = extract("<Box color='red'", &[jsx_component("Box")]);
    assert!(result.jsx.is_empty());
    assert!(!result.diagnostics.is_empty());
}

// --- regression tests for over-extraction ---

#[test]
fn member_of_a_named_component_is_not_extracted() {
    // Only factories like `styled` accept member tags on a named import.
    assert_yaml_snapshot!(
        extract("<Box.Item color='red' />", &[jsx_component("Box")]),
        @r#"
    jsx: []
    diagnostics: []
    "#,
    );
}

#[test]
fn styled_factory_member_chain_is_extracted() {
    assert_yaml_snapshot!(
        extract("<styled.section color='red' />", &[styled("styled")]),
        @"
    jsx:
      - category: jsx
        kind: factory
        name: styled.section
        alias: styled
        data:
          color: red
        span:
          start: 0
          end: 30
    diagnostics: []
    ",
    );
}

#[test]
fn matched_jsx_element_with_no_props_emits_empty_object() {
    // Component is the signal even without props (e.g. recipe usage).
    assert_yaml_snapshot!(
        extract("<Box />", &[jsx_component("Box")]),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data: {}
        span:
          start: 0
          end: 7
    diagnostics: []
    ",
    );
}

// --- constant folding + AST unwraps inside JSX expression containers ---

#[test]
fn parenthesized_attribute_value() {
    assert_yaml_snapshot!(
        extract("<Box style={({ color: 'red' })} />", &[jsx_component("Box")]),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          style:
            color: red
        span:
          start: 0
          end: 34
    diagnostics: []
    ",
    );
}

#[test]
fn ts_as_const_attribute_value() {
    assert_yaml_snapshot!(
        extract(
            "<Box style={{ color: 'red' } as const} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          style:
            color: red
        span:
          start: 0
          end: 41
    diagnostics: []
    ",
    );
}

#[test]
fn ts_satisfies_attribute_value() {
    assert_yaml_snapshot!(
        extract(
            "<Box style={{ color: 'red' } satisfies any} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          style:
            color: red
        span:
          start: 0
          end: 46
    diagnostics: []
    ",
    );
}

#[test]
fn jsx_style_multiline_template_literal_collapses_whitespace() {
    let source = indoc! {r##"
        <Box
          marginTop="3"
          display="flex"
          flexDir="column"
          background="#e879f91a"
          backgroundSize="8px 8px"
          style={{
            backgroundImage: `linear-gradient(
              135deg,
              #d946ef80 10%,
              transparent 0,
              transparent 50%,
              #d946ef80 0,
              #d946ef80 60%,
              transparent 0,
              transparent
            )`,
          }}
        />
    "##};

    let result = extract(source, &[jsx_component("Box")]);
    assert_yaml_snapshot!(jsx_data_for(&result.jsx, "Box"), @r##"
    - marginTop: "3"
      display: flex
      flexDir: column
      background: "#e879f91a"
      backgroundSize: 8px 8px
      style:
        backgroundImage: "linear-gradient( 135deg, #d946ef80 10%, transparent 0, transparent 50%, #d946ef80 0, #d946ef80 60%, transparent 0, transparent )"
    "##);
}

#[test]
fn unary_in_attribute_value() {
    assert_yaml_snapshot!(
        extract(
            "<Box margin={-4} opacity={-0.5} disabled={!false} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          margin: -4
          opacity: -0.5
          disabled: true
        span:
          start: 0
          end: 52
    diagnostics: []
    ",
    );
}

#[test]
fn binary_in_attribute_value() {
    assert_yaml_snapshot!(
        extract(
            "<Box width={'50' + '%'} margin={2 + 3} padding={2 * 4} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          width: 50%
          margin: 5
          padding: 8
        span:
          start: 0
          end: 57
    diagnostics: []
    ",
    );
}

#[test]
fn template_literal_attribute_value() {
    assert_yaml_snapshot!(
        extract(
            "<Box color={`red`} font={`sans \\n serif`} />",
            &[jsx_component("Box")],
        ),
        @r#"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: red
          font: sans serif
        span:
          start: 0
          end: 44
    diagnostics: []
    "#,
    );
}

#[test]
fn template_literal_with_interpolation_attribute_is_skipped() {
    assert_yaml_snapshot!(
        extract(
            "<Box color={`${dynamic}px`} fontSize='lg' />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          fontSize: lg
        span:
          start: 0
          end: 44
    diagnostics: []
    ",
    );
}

#[test]
fn literal_object_spread_inside_attribute_object() {
    assert_yaml_snapshot!(
        extract(
            "<Box style={{ ...{ color: 'red', size: 'lg' }, fontSize: 14 }} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          style:
            color: red
            size: lg
            fontSize: 14
        span:
          start: 0
          end: 65
    diagnostics: []
    ",
    );
}

#[test]
fn computed_key_inside_attribute_object() {
    assert_yaml_snapshot!(
        extract(
            "<Box style={{ ['col' + 'or']: 'red', [42]: 'fortytwo' }} />",
            &[jsx_component("Box")],
        ),
        @r#"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          style:
            color: red
            "42": fortytwo
        span:
          start: 0
          end: 59
    diagnostics: []
    "#,
    );
}

#[test]
fn literal_object_spread_attribute() {
    assert_yaml_snapshot!(
        extract(
            "<Box {...({ color: 'red' } as const)} fontSize='lg' />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: red
          fontSize: lg
        span:
          start: 0
          end: 54
    diagnostics: []
    ",
    );
}

#[test]
fn nested_folding_inside_attribute() {
    // Combine parens, TS cast, unary, binary, template, computed key.
    assert_yaml_snapshot!(
        extract(
            "<Box style={((({ ['m' + 'argin']: -2 * 4, color: `red` } as const)))} />",
            &[jsx_component("Box")],
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          style:
            margin: -8
            color: red
        span:
          start: 0
          end: 72
    diagnostics: []
    ",
    );
}

#[test]
fn css_prop_aliases_extract_on_styled_factory() {
    assert_yaml_snapshot!(
        extract(
            "<styled.div css={{ bg: 'red.200' }} inputCss={{ color: 'blue.300' }} />",
            &[styled("styled")],
        ),
        @"
    jsx:
      - category: jsx
        kind: factory
        name: styled.div
        alias: styled
        data:
          css:
            bg: red.200
          inputCss:
            color: blue.300
        span:
          start: 0
          end: 71
    diagnostics: []
    ",
    );
}

#[test]
fn css_prop_aliases_with_array_values_extract() {
    assert_yaml_snapshot!(
        extract(
            "<styled.div inputCss={[{ bg: 'red.200' }, { color: 'blue.300' }]} />",
            &[styled("styled")],
        ),
        @"
    jsx:
      - category: jsx
        kind: factory
        name: styled.div
        alias: styled
        data:
          inputCss:
            - bg: red.200
            - color: blue.300
        span:
          start: 0
          end: 68
    diagnostics: []
    ",
    );
}

#[test]
fn css_prop_aliases_extract_in_minimal_mode() {
    assert_yaml_snapshot!(
        extract_with_jsx_config(
            "<styled.div color='red' css={{ bg: 'red.200' }} wrapperCss={{ p: '4' }} />",
            &[styled("styled")],
            JsxExtractionConfig {
                style_props: JsxStyleProps::Minimal,
                ..Default::default()
            },
        ),
        @r#"
    jsx:
      - category: jsx
        kind: factory
        name: styled.div
        alias: styled
        data:
          css:
            bg: red.200
          wrapperCss:
            p: "4"
        span:
          start: 0
          end: 74
    diagnostics: []
    "#,
    );
}

#[test]
fn css_prop_aliases_extract_on_configured_components_in_minimal_mode() {
    let mut jsx = JsxExtractionConfig {
        style_props: JsxStyleProps::Minimal,
        ..Default::default()
    };
    jsx.component_names.insert("MyComponent".into());

    assert_yaml_snapshot!(
        extract_with_jsx_config(
            "<MyComponent color='red' css={{ bg: 'red.200' }} inputCss={{ color: 'blue.300' }} />",
            &[],
            jsx,
        ),
        @"
    jsx:
      - category: jsx
        kind: component
        name: MyComponent
        alias: MyComponent
        data:
          css:
            bg: red.200
          inputCss:
            color: blue.300
        span:
          start: 0
          end: 84
    diagnostics: []
    ",
    );
}

// --- attribute overwrite & spread interleaving ---

#[test]
fn explicit_then_spread_then_explicit_keeps_first_position() {
    // Last `color` value wins; the first `color` keeps its position.
    assert_yaml_snapshot!(
        extract(
            "<Box color='never.100' padding='4' {...{ color: 'never.200' }} color='after.300' margin={2} />",
            &[jsx_component("Box")],
        ),
        @r#"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          color: after.300
          padding: "4"
          margin: 2
        span:
          start: 0
          end: 94
    diagnostics: []
    "#,
    );
}

#[test]
fn static_jsx_spreads_follow_strict_component_prop_policy() {
    let mut jsx = JsxExtractionConfig::default();
    jsx.component_names.insert("Panel".into());
    jsx.component_strict.insert("Panel".into());
    jsx.component_props
        .insert("Panel".into(), ["color".into()].into_iter().collect());

    assert_yaml_snapshot!(
        extract_with_jsx_config(
            "<Panel background='direct' {...{ background: 'spread', color: 'red' }} padding='4' />",
            &[],
            jsx,
        ),
        @r#"
    jsx:
      - category: jsx
        kind: component
        name: Panel
        alias: Panel
        data:
          color: red
        span:
          start: 0
          end: 85
    diagnostics: []
    "#,
    );
}

#[test]
fn static_jsx_spreads_follow_component_blocklist_policy() {
    let mut jsx = JsxExtractionConfig {
        valid_style_props: ["background".into(), "color".into(), "padding".into()]
            .into_iter()
            .collect(),
        ..Default::default()
    };
    jsx.component_names.insert("Panel".into());
    jsx.component_blocklist
        .insert("Panel".into(), ["background".into()].into_iter().collect());

    assert_yaml_snapshot!(
        extract_with_jsx_config(
            "<Panel background='direct' {...{ background: 'spread', color: 'red' }} padding='4' />",
            &[],
            jsx,
        ),
        @r#"
    jsx:
      - category: jsx
        kind: component
        name: Panel
        alias: Panel
        data:
          color: red
          padding: "4"
        span:
          start: 0
          end: 85
    diagnostics: []
    "#,
    );
}

// --- JSX-inside-JSX attribute values ---

#[test]
fn attribute_with_nested_jsx_element_drops_that_attribute() {
    // `icon={<svg />}` — value is a JSX element, not a literal. The
    // attribute is skipped; sibling literal attributes still extract.
    assert_yaml_snapshot!(
        extract(
            "<Box icon={<svg />} ml='2' />",
            &[jsx_component("Box")],
        ),
        @r#"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          ml: "2"
        span:
          start: 0
          end: 29
    diagnostics: []
    "#,
    );
}

#[test]
fn spread_with_nested_jsx_element_drops_the_spread() {
    // `{...{ icon: <svg /> }}` — spread source can't fold because one
    // entry is a JSX element. The spread drops entirely; sibling
    // attributes still extract.
    assert_yaml_snapshot!(
        extract(
            "<Box ml='4' {...{ icon: <svg /> }} />",
            &[jsx_component("Box")],
        ),
        @r#"
    jsx:
      - category: jsx
        kind: component
        name: Box
        alias: Box
        data:
          ml: "4"
        span:
          start: 0
          end: 37
    diagnostics: []
    "#,
    );
}

#[test]
fn styled_factory_tagged_template_does_not_extract() {
    assert_yaml_snapshot!(
        extract("const baseStyle = styled.div`color: red;`", &[styled("styled")]),
        @r"
    jsx: []
    diagnostics: []
    ",
    );
}

// --- JSX kind classification ---

#[test]
fn styled_factory_member_tag_is_classified_as_factory() {
    let result = extract("<styled.div color='red' />", &[styled("styled")]);
    assert_eq!(result.jsx.len(), 1);
    assert_eq!(result.jsx[0].name, "styled.div");
    assert_eq!(result.jsx[0].kind, JsxKind::Factory);
}

#[test]
fn pattern_jsx_name_is_classified_as_pattern() {
    let config = jsx_kind_config(["styled", "Stack"], &[("Stack", JsxKind::Pattern)])
        .with_jsx_framework(true);
    let result = extract_jsx(
        "<Stack gap='4' />",
        "fixture.tsx",
        &[jsx_component("Stack")],
        &config,
    );
    assert_eq!(result.jsx.len(), 1);
    assert_eq!(result.jsx[0].name, "Stack");
    assert_eq!(result.jsx[0].kind, JsxKind::Pattern);
}

#[test]
fn recipe_jsx_name_is_classified_as_recipe() {
    let config = jsx_kind_config(["styled", "Button"], &[("Button", JsxKind::Recipe)])
        .with_jsx_framework(true);
    let result = extract_jsx(
        "<Button size='lg' />",
        "fixture.tsx",
        &[jsx_component("Button")],
        &config,
    );
    assert_eq!(result.jsx.len(), 1);
    assert_eq!(result.jsx[0].name, "Button");
    assert_eq!(result.jsx[0].kind, JsxKind::Recipe);
}

#[test]
fn plain_configured_component_is_classified_as_component() {
    let result = extract("<Box color='red' />", &[jsx_component("Box")]);
    assert_eq!(result.jsx.len(), 1);
    assert_eq!(result.jsx[0].name, "Box");
    assert_eq!(result.jsx[0].kind, JsxKind::Component);
}
