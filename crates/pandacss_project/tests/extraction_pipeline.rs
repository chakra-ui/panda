//! End-to-end extraction through `Project`: extract → parse recipes
//! → encode atoms.

use crate::common::{create_project, sorted_atoms};
use indoc::indoc;
use insta::assert_yaml_snapshot;
use pandacss_project::Project;
use pandacss_system::{ParseTransforms, SourceTransformFn};
use serde_json::json;

#[test]
fn parse_file_routes_css_cva_and_sva_to_the_right_pipelines() {
    // The interesting bit is the *atoms* the multi-call file
    // produces; routing counts are simple asserts.
    let mut project = create_project(json!({}));
    let src = indoc! {r"
        import { css, cva, sva } from '@panda/css';
        css({ color: 'red' });
        cva({ base: { padding: '4px' } });
        sva({ slots: ['root'], base: { root: { margin: '8px' } } });
    "};
    let report = project.parse_file("fixture.tsx", src);
    assert_eq!(report.css_calls, 1);
    assert_eq!(report.cva_calls, 1);
    assert_eq!(report.sva_calls, 1);
    assert_yaml_snapshot!(project.summary(), @r"
    filesProcessed: 1
    atomCount: 3
    recipeCount: 1
    slotRecipeCount: 1
    ");
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    - prop: margin
      value: 8px
      conditions: []
    - prop: padding
      value: 4px
      conditions: []
    ");
}

#[test]
fn parser_before_source_transform_runs_before_extraction() {
    let mut project = create_project(json!({}));
    let mut transform = |_path: &str, source: &str| Ok(Some(source.replace("__COLOR__", "'red'")));

    let report = project.parse_file_with(
        "fixture.tsx",
        "import { css } from '@panda/css'; css({ color: __COLOR__ });",
        ParseTransforms {
            source: Some(&mut transform as &mut SourceTransformFn<'_>),
            ..Default::default()
        },
    );

    assert_eq!(report.css_calls, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    ");
}

#[test]
fn parser_before_source_transform_is_skipped_for_cached_source() {
    let mut project = create_project(json!({}));
    let mut calls = 0;
    let mut transform = |_path: &str, source: &str| {
        calls += 1;
        Ok(Some(source.replace("__COLOR__", "'red'")))
    };
    let source = "import { css } from '@panda/css'; css({ color: __COLOR__ });";

    project.parse_file_with(
        "fixture.tsx",
        source,
        ParseTransforms {
            source: Some(&mut transform as &mut SourceTransformFn<'_>),
            ..Default::default()
        },
    );
    project.parse_file_with(
        "fixture.tsx",
        source,
        ParseTransforms {
            source: Some(&mut transform as &mut SourceTransformFn<'_>),
            ..Default::default()
        },
    );

    assert_eq!(calls, 1);
}

#[test]
fn cva_base_conditional_value_emits_both_branches() {
    // A ternary value inside a cva base resolves to either branch at runtime;
    // the encoder expands it into both atoms.
    let mut project = create_project(json!({}));
    let src = indoc! {r"
        import { cva } from '@panda/css';
        export function C(props){ return cva({ base: { padding: props.cond ? '4px' : '8px' } }); }
    "};
    project.parse_file("fixture.tsx", src);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: padding
      value: 4px
      conditions: []
    - prop: padding
      value: 8px
      conditions: []
    ");
}

#[test]
fn jsx_style_props_feed_the_encoder() {
    // A JSX usage routes into the same encoder pipeline as css().
    let mut project = create_project(json!({
        "jsxFramework": "react"
    }));
    let report = project.parse_file(
        "a.tsx",
        indoc! {r"
            import { Box } from '@panda/jsx';
            const el = <Box color='red' padding='4px' />;
        "},
    );
    assert_eq!(report.jsx_usages, 1);
    assert_eq!(report.css_calls, 0);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    - prop: padding
      value: 4px
      conditions: []
    ");
}

#[test]
fn jsx_condition_props_feed_conditioned_atoms() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "conditions": {
            "hover": "&:hover"
        },
        "theme": {
            "breakpoints": {
                "md": "768px"
            }
        }
    }));
    let report = project.parse_file(
        "a.tsx",
        indoc! {r"
            import { Box } from '@panda/jsx';
            const el = <Box color='blue' _hover={{ color: 'red' }} md={{ padding: '4px' }} />;
        "},
    );
    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: blue
      conditions: []
    - prop: color
      value: red
      conditions:
        - _hover
    - prop: padding
      value: 4px
      conditions:
        - md
    ");
}

#[test]
fn jsx_factory_call_base_styles_feed_the_encoder() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "jsxFactory": "panda"
    }));

    let report = project.parse_file(
        "notice.tsx",
        indoc! {r"
            import { panda } from '@panda/jsx';

            const Notice = panda('div', {
              base: {
                fontFamily: 'Monaspace Neon',
                background: 'pink',
                paddingInline: '16px',
                paddingBlock: '16px',
              },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: background
      value: pink
      conditions: []
    - prop: fontFamily
      value: Monaspace Neon
      conditions: []
    - prop: paddingBlock
      value: 16px
      conditions: []
    - prop: paddingInline
      value: 16px
      conditions: []
    ");
}

#[test]
fn jsx_factory_call_plain_style_object_stays_atomic_css() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "jsxFactory": "panda"
    }));

    let report = project.parse_file(
        "notice.tsx",
        indoc! {r"
            import { panda } from '@panda/jsx';

            const Notice = panda('div', {
              color: 'red',
              padding: '4px',
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(project.summary(), @r"
    filesProcessed: 1
    atomCount: 2
    recipeCount: 0
    slotRecipeCount: 0
    ");
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    - prop: padding
      value: 4px
      conditions: []
    ");
}

#[test]
fn jsx_factory_call_recipe_variants_feed_the_encoder() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "jsxFactory": "panda"
    }));

    let report = project.parse_file(
        "notice.tsx",
        indoc! {r"
            import { panda } from '@panda/jsx';

            const Notice = panda('div', {
              base: {
                display: 'inline-flex',
              },
              variants: {
                size: {
                  sm: { fontSize: '12px' },
                  lg: { fontSize: '18px' },
                },
                tone: {
                  info: { color: 'blue' },
                  danger: { color: 'red' },
                },
              },
              defaultVariants: {
                size: 'sm',
                tone: 'info',
              },
              compoundVariants: [
                {
                  size: 'lg',
                  tone: 'danger',
                  css: { fontWeight: 'bold' },
                },
              ],
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(project.summary(), @r"
    filesProcessed: 1
    atomCount: 6
    recipeCount: 1
    slotRecipeCount: 0
    ");
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: blue
      conditions: []
    - prop: color
      value: red
      conditions: []
    - prop: display
      value: inline-flex
      conditions: []
    - prop: fontSize
      value: 12px
      conditions: []
    - prop: fontSize
      value: 18px
      conditions: []
    - prop: fontWeight
      value: bold
      conditions: []
    ");
}

#[test]
fn jsx_factory_property_call_variants_without_base_feed_the_encoder() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "jsxFactory": "panda"
    }));

    let report = project.parse_file(
        "notice.tsx",
        indoc! {r"
            import { panda } from '@panda/jsx';

            const Notice = panda.div({
              variants: {
                size: {
                  sm: { fontSize: '12px' },
                  lg: { fontSize: '18px' },
                },
              },
              compoundVariants: [
                {
                  size: 'lg',
                  css: { fontWeight: 'bold' },
                },
              ],
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(project.summary(), @r"
    filesProcessed: 1
    atomCount: 3
    recipeCount: 1
    slotRecipeCount: 0
    ");
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: fontSize
      value: 12px
      conditions: []
    - prop: fontSize
      value: 18px
      conditions: []
    - prop: fontWeight
      value: bold
      conditions: []
    ");
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "end-to-end fixture with inline recipe + atom snapshots"
)]
fn jsx_factory_default_props_route_imported_recipe_usage() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "conditions": {
            "hover": "&:hover",
            "dark": "[data-theme=dark] &"
        },
        "theme": {
            "tokens": {
                "colors": {
                    "amber": {
                        "400": { "value": "#fbbf24" },
                        "500": { "value": "#f59e0b" }
                    },
                    "sky": {
                        "200": { "value": "#bae6fd" },
                        "300": { "value": "#7dd3fc" }
                    }
                }
            },
            "recipes": {
                "button": {
                    "className": "button",
                    "jsx": ["Button"],
                    "base": { "display": "inline-flex" },
                    "variants": {
                        "size": {
                            "sm": { "fontSize": "12px" },
                            "md": { "fontSize": "14px" }
                        },
                        "variant": {
                            "first": { "background": "blue" },
                            "second": { "background": "red" }
                        }
                    },
                    "defaultVariants": { "size": "sm" }
                }
            }
        },
        "utilities": {
            "color": { "className": "c", "values": "colors" }
        }
    }));

    let report = project.parse_file(
        "button.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';
            import { button as aliasedButton } from '@panda/recipes';

            const Button = styled('button', aliasedButton, {
              defaultProps: {
                size: 'md',
                variant: 'second',
                color: {
                  base: 'amber.400',
                  _dark: 'sky.300',
                  _hover: {
                    base: 'amber.500',
                    _dark: 'sky.200',
                  },
                },
              },
            });

            export default function Page() {
              return <Button>Click me!</Button>;
            }
        "},
    );

    assert_eq!(report.jsx_usages, 2);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: amber.400
      conditions: []
    - prop: color
      value: sky.300
      conditions:
        - _dark
    - prop: color
      value: amber.500
      conditions:
        - _hover
    - prop: color
      value: sky.200
      conditions:
        - _hover
        - _dark
    ");
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @"
    base:
      - recipe: button
        slot: ~
        className: button
        entries:
          - prop: display
            value: inline-flex
            conditions: []
    variants:
      - recipe: button
        slot: ~
        className: button--size_sm
        entries:
          - prop: fontSize
            value: 12px
            conditions: []
      - recipe: button
        slot: ~
        className: button--size_md
        entries:
          - prop: fontSize
            value: 14px
            conditions: []
      - recipe: button
        slot: ~
        className: button--variant_second
        entries:
          - prop: background
            value: red
            conditions: []
    atomic: []
    ");
}

fn button_recipe_project() -> pandacss_project::Project {
    create_project(json!({
        "jsxFramework": "react",
        "theme": {
            "recipes": {
                "button": {
                    "className": "button",
                    "base": { "display": "inline-flex" },
                    "variants": {
                        "size": {
                            "sm": { "fontSize": "12px" },
                            "md": { "fontSize": "14px" }
                        }
                    },
                    "defaultVariants": { "size": "sm" }
                }
            }
        },
        "utilities": {
            "color": { "className": "c" }
        }
    }))
}

#[test]
fn jsx_factory_default_props_resolve_namespace_and_local_recipe_idents() {
    let mut project = button_recipe_project();
    let report = project.parse_file(
        "button.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';
            import * as recipes from '@panda/recipes';
            import { button } from '@panda/recipes';

            const recipe = button;
            const FromNs = styled('button', recipes.button, {
              defaultProps: { size: 'md', color: 'red' },
            });
            const FromAlias = styled('span', recipe, {
              defaultProps: { size: 'sm', color: 'blue' },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 2);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: blue
      conditions: []
    - prop: color
      value: red
      conditions: []
    ");
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @"
    base:
      - recipe: button
        slot: ~
        className: button
        entries:
          - prop: display
            value: inline-flex
            conditions: []
    variants:
      - recipe: button
        slot: ~
        className: button--size_sm
        entries:
          - prop: fontSize
            value: 12px
            conditions: []
      - recipe: button
        slot: ~
        className: button--size_md
        entries:
          - prop: fontSize
            value: 14px
            conditions: []
    atomic: []
    ");
}

#[test]
fn jsx_factory_default_props_route_imported_slot_recipe_usage() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "theme": {
            "slotRecipes": {
                "card": {
                    "className": "card",
                    "slots": ["root", "title"],
                    "base": {
                        "root": { "display": "flex" },
                        "title": { "fontWeight": "bold" }
                    },
                    "variants": {
                        "size": {
                            "sm": { "root": { "padding": "4px" } },
                            "md": { "root": { "padding": "8px" } }
                        }
                    }
                }
            }
        }
    }));

    let report = project.parse_file(
        "card.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';
            import { card } from '@panda/recipes';

            const Card = styled('div', card, {
              defaultProps: {
                size: 'md',
                color: 'blue',
              },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: blue
      conditions: []
    ");
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @r"
    base:
      - recipe: card
        slot: root
        className: card__root
        entries:
          - prop: display
            value: flex
            conditions: []
      - recipe: card
        slot: title
        className: card__title
        entries:
          - prop: fontWeight
            value: bold
            conditions: []
    variants:
      - recipe: card
        slot: root
        className: card__root--size_md
        entries:
          - prop: padding
            value: 8px
            conditions: []
    atomic: []
    ");
}

#[test]
fn jsx_factory_default_props_preserve_token_call_identity() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "theme": {
            "tokens": {
                "colors": { "red": { "500": { "value": "#ef4444" } } }
            }
        }
    }));
    project.parse_file(
        "box.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';
            import { token } from '@panda/tokens';

            const Box = styled('div', { display: 'block' }, {
              defaultProps: { color: token('colors.red.500') },
            });
        "},
    );

    let color = project
        .atoms()
        .iter()
        .find(|atom| atom.prop() == "color")
        .expect("color atom");
    assert!(
        matches!(
            color.value(),
            pandacss_encoder::AtomValue::Token { path, value }
                if &**path == "colors.red.500" && &**value == "#ef4444"
        ),
        "token() in defaultProps preserved identity, got {:?}",
        color.value(),
    );
}

#[test]
fn jsx_factory_default_props_extract_only_style_props() {
    let recipe_or_styles = ["frame", "{}", "{ base: {} }"];

    for recipe_or_style in recipe_or_styles {
        let mut project = create_project(json!({
            "jsxFramework": "react",
            "theme": {
                "recipes": {
                    "frame": { "base": {} }
                }
            },
            "utilities": {
                "customStyle": { "className": "custom" }
            },
            "conditions": {
                "hover": "&:hover"
            }
        }));

        let source = indoc! {r"
            import { styled } from '@panda/jsx';
            import { frame } from '@panda/recipes';
            import { ArkFrame } from '@ark-ui/react';

            const srcDoc = '<html><head><style>body { margin: 0; }</style></head><body><div /></body></html>';

            const StyledFrame = styled(ArkFrame, RECIPE_OR_STYLES, {
              defaultProps: {
                srcDoc,
                title: 'Preview',
                id: 'frame',
                tabIndex: 0,

                color: 'red',
                customStyle: 'value',
                _hover: { color: 'blue' },
                css: { marginTop: '8px' },
                '--frame-color': 'red',
              },
              forwardProps: ['srcDoc'],
            });
        "}.replace("RECIPE_OR_STYLES", recipe_or_style);

        project.parse_file("frame.tsx", &source);

        insta::allow_duplicates! {
            assert_yaml_snapshot!(sorted_atoms(&project), @r#"
            - prop: "--frame-color"
              value: red
              conditions: []
            - prop: color
              value: red
              conditions: []
            - prop: color
              value: blue
              conditions:
                - _hover
            - prop: customStyle
              value: value
              conditions: []
            - prop: marginTop
              value: 8px
              conditions: []
            "#);
        }
    }
}

#[test]
fn jsx_factory_inline_style_default_props_emit_atoms() {
    let mut project = create_project(json!({ "jsxFramework": "react" }));
    let report = project.parse_file(
        "box.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const Box = styled('div', { color: 'red' }, {
              defaultProps: {
                marginTop: '8px',
                background: 'blue',
              },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: background
      value: blue
      conditions: []
    - prop: color
      value: red
      conditions: []
    - prop: marginTop
      value: 8px
      conditions: []
    ");
}

#[test]
fn jsx_factory_inline_recipe_default_props_emit_leftover_style_atoms() {
    let mut project = create_project(json!({ "jsxFramework": "react" }));
    let report = project.parse_file(
        "button.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const Button = styled('button', {
              base: { color: 'red' },
              variants: {
                size: {
                  sm: { padding: '2px' },
                  md: { padding: '8px' },
                },
              },
            }, {
              defaultProps: {
                size: 'md',
                marginTop: '8px',
              },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    - prop: marginTop
      value: 8px
      conditions: []
    - prop: padding
      value: 2px
      conditions: []
    - prop: padding
      value: 8px
      conditions: []
    ");
}

#[test]
fn jsx_factory_nested_conditions_and_css_prop_in_default_props() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "conditions": { "hover": "&:hover" }
    }));
    let report = project.parse_file(
        "box.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const Box = styled('div', { display: 'block' }, {
              defaultProps: {
                color: { base: 'amber.400', _hover: 'amber.500' },
                css: { marginTop: '8px' },
              },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: amber.400
      conditions: []
    - prop: color
      value: amber.500
      conditions:
        - _hover
    - prop: display
      value: block
      conditions: []
    - prop: marginTop
      value: 8px
      conditions: []
    ");
}

#[test]
fn jsx_factory_arrow_default_props_fold_on_imported_recipe() {
    let mut project = create_project(json!({
        "jsxFramework": "solid",
        "theme": {
            "recipes": {
                "button": {
                    "base": { "display": "inline-flex" },
                    "variants": {
                        "size": {
                            "sm": { "fontSize": "12px" },
                            "md": { "fontSize": "14px" }
                        }
                    }
                }
            }
        }
    }));

    let report = project.parse_file(
        "button.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';
            import { button } from '@panda/recipes';

            const Button = styled('button', button, {
              defaultProps: () => ({
                size: 'md',
                color: 'blue',
              }),
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: blue
      conditions: []
    ");
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @r"
    base:
      - recipe: button
        slot: ~
        className: button
        entries:
          - prop: display
            value: inline-flex
            conditions: []
    variants:
      - recipe: button
        slot: ~
        className: button--size_md
        entries:
          - prop: fontSize
            value: 14px
            conditions: []
    atomic: []
    ");
}

#[test]
fn jsx_factory_function_default_props_fold_on_inline_style() {
    let mut project = create_project(json!({ "jsxFramework": "solid" }));
    let report = project.parse_file(
        "box.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const Box = styled('div', { color: 'red' }, {
              defaultProps: function () {
                return { marginTop: '8px' };
              },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    - prop: marginTop
      value: 8px
      conditions: []
    ");
}

#[test]
fn jsx_factory_arrow_block_and_method_default_props_fold() {
    let mut project = create_project(json!({ "jsxFramework": "solid" }));
    let report = project.parse_file(
        "box.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const Arrow = styled('div', { color: 'red' }, {
              defaultProps: () => {
                return { marginTop: '8px' };
              },
            });

            const Method = styled('span', { color: 'blue' }, {
              defaultProps() {
                return { padding: '4px' };
              },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 2);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: blue
      conditions: []
    - prop: color
      value: red
      conditions: []
    - prop: marginTop
      value: 8px
      conditions: []
    - prop: padding
      value: 4px
      conditions: []
    ");
}

#[test]
fn jsx_factory_identifier_function_default_props_fold() {
    let mut project = create_project(json!({ "jsxFramework": "solid" }));
    let report = project.parse_file(
        "box.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const arrowDefaults = () => ({ marginTop: '8px' });
            function functionDefaults() {
              return { padding: '4px' };
            }

            const Arrow = styled('div', { color: 'red' }, { defaultProps: arrowDefaults });
            const Fn = styled('span', { color: 'blue' }, { defaultProps: functionDefaults });
        "},
    );

    assert_eq!(report.jsx_usages, 2);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: blue
      conditions: []
    - prop: color
      value: red
      conditions: []
    - prop: marginTop
      value: 8px
      conditions: []
    - prop: padding
      value: 4px
      conditions: []
    ");
}

#[test]
fn jsx_factory_required_param_default_props_are_not_invented() {
    let mut project = create_project(json!({ "jsxFramework": "solid" }));
    let report = project.parse_file(
        "box.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const Box = styled('div', { color: 'red' }, {
              defaultProps: (color) => ({ color, marginTop: '8px' }),
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    ");
}

#[test]
fn tagged_templates_are_ignored_in_object_syntax() {
    let mut project = create_project(json!({}));

    let report = project.parse_file(
        "text.tsx",
        indoc! {r"
            import { css } from '@panda/css';
            import { styled } from '@panda/jsx';

            const cssText = css`color: red;`;
            const StyledText = styled('span')`
              padding: 4px;
            `;
        "},
    );

    assert_yaml_snapshot!(report, @r"
    cssCalls: 0
    cvaCalls: 0
    svaCalls: 0
    jsxUsages: 0
    diagnostics: []
    ");
    assert_yaml_snapshot!(sorted_atoms(&project), @"[]");
}

#[test]
fn bare_slot_recipe_component_in_vue_template_emits_recipe_css() {
    // The nuxt sandbox shape: components wrapping the `custom` slot recipe via
    // createSlotRecipeContext, consumed prop-less from a .vue template. The
    // inferred jsx names (`Custom.Root`, `Custom.Label`) plus the template
    // `emit_empty` rule must produce the recipe base CSS without any props.
    let mut project = create_project(json!({
        "jsxFramework": "vue",
        "theme": {
            "slotRecipes": {
                "custom": {
                    "slots": ["root", "label"],
                    "base": {
                        "root": { "background": "red" },
                        "label": { "fontWeight": "medium" }
                    },
                    "variants": {
                        "size": {
                            "sm": { "root": { "padding": "10px" } }
                        }
                    },
                    "defaultVariants": { "size": "sm" }
                }
            }
        }
    }));

    let report = project.parse_file(
        "page.vue",
        indoc! {r#"
            <template>
              <Custom.Root>
                <Custom.Label>Hello</Custom.Label>
              </Custom.Root>
            </template>
            <script setup lang="ts">
            import * as Custom from '../components/custom'
            </script>
        "#},
    );

    assert_eq!(report.jsx_usages, 2);
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @"
    base:
      - recipe: custom
        slot: root
        className: custom__root
        entries:
          - prop: background
            value: red
            conditions: []
      - recipe: custom
        slot: label
        className: custom__label
        entries:
          - prop: fontWeight
            value: medium
            conditions: []
    variants:
      - recipe: custom
        slot: root
        className: custom__root--size_sm
        entries:
          - prop: padding
            value: 10px
            conditions: []
    atomic: []
    ");
}

#[test]
fn kebab_case_recipe_component_in_vue_template_selects_variants() {
    // Vue templates may reference the PascalCase binding as `<custom-root>`;
    // the inferred `CustomRoot` jsx name must match and route variants.
    let mut project = create_project(json!({
        "jsxFramework": "vue",
        "theme": {
            "slotRecipes": {
                "custom": {
                    "slots": ["root"],
                    "base": { "root": { "background": "red" } },
                    "variants": {
                        "size": {
                            "md": { "root": { "padding": "20px" } }
                        }
                    }
                }
            }
        }
    }));

    let report = project.parse_file(
        "page.vue",
        indoc! {r#"
            <template>
              <custom-root size="md" />
            </template>
        "#},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @"
    base:
      - recipe: custom
        slot: root
        className: custom__root
        entries:
          - prop: background
            value: red
            conditions: []
    variants:
      - recipe: custom
        slot: root
        className: custom__root--size_md
        entries:
          - prop: padding
            value: 20px
            conditions: []
    atomic: []
    ");
}

#[test]
fn same_name_shorthand_variant_in_vue_template_selects_variants() {
    // Vue 3.4 same-name shorthand: `:size` binds the script `size` constant,
    // so the variant resolves through the script scope.
    let mut project = create_project(json!({
        "jsxFramework": "vue",
        "theme": {
            "slotRecipes": {
                "custom": {
                    "slots": ["root"],
                    "base": { "root": { "background": "red" } },
                    "variants": {
                        "size": {
                            "md": { "root": { "padding": "20px" } }
                        }
                    }
                }
            }
        }
    }));

    let report = project.parse_file(
        "page.vue",
        indoc! {r#"
            <template>
              <Custom.Root :size />
            </template>
            <script setup lang="ts">
            import * as Custom from '../components/custom'
            const size = 'md'
            </script>
        "#},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @"
    base:
      - recipe: custom
        slot: root
        className: custom__root
        entries:
          - prop: background
            value: red
            conditions: []
    variants:
      - recipe: custom
        slot: root
        className: custom__root--size_md
        entries:
          - prop: padding
            value: 20px
            conditions: []
    atomic: []
    ");
}

#[test]
fn named_slot_recipe_member_tag_routes_recipe_and_style_props() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "theme": {
            "slotRecipes": {
                "tabs": {
                    "jsx": ["Tabs"],
                    "slots": ["root", "trigger"],
                    "base": {
                        "root": { "display": "flex" },
                        "trigger": { "color": "blue" }
                    },
                    "variants": {
                        "size": {
                            "sm": {
                                "root": { "gap": "4px" },
                                "trigger": { "fontSize": "12px" }
                            }
                        }
                    }
                }
            }
        }
    }));

    let report = project.parse_file(
        "tabs.tsx",
        indoc! {r"
            import { Tabs } from '@panda/jsx';

            const el = <Tabs.Trigger size='sm' padding='2px' />;
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: padding
      value: 2px
      conditions: []
    ");
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @r"
    base:
      - recipe: tabs
        slot: root
        className: tabs__root
        entries:
          - prop: display
            value: flex
            conditions: []
      - recipe: tabs
        slot: trigger
        className: tabs__trigger
        entries:
          - prop: color
            value: blue
            conditions: []
    variants:
      - recipe: tabs
        slot: root
        className: tabs__root--size_sm
        entries:
          - prop: gap
            value: 4px
            conditions: []
      - recipe: tabs
        slot: trigger
        className: tabs__trigger--size_sm
        entries:
          - prop: fontSize
            value: 12px
            conditions: []
    atomic: []
    ");
}

#[test]
fn jsx_css_prop_object_feeds_styles() {
    // The `css` prop's object value is treated as nested styles, not a flat
    // `css`-named atom.
    let mut project = create_project(json!({
        "jsxFramework": "react"
    }));
    project.parse_file(
        "a.tsx",
        indoc! {r"
            import { Box } from '@panda/jsx';
            const el = <Box css={{ color: 'red', fontSize: 'lg' }} />;
        "},
    );
    assert_yaml_snapshot!(sorted_atoms(&project), @"
    - prop: color
      value: red
      conditions: []
    - prop: fontSize
      value: lg
      conditions: []
    ");
}

#[test]
fn jsx_css_prop_array_merges_each_object() {
    // Array form `css={[{...}, {...}]}` — each entry contributes atoms.
    let mut project = create_project(json!({
        "jsxFramework": "react"
    }));
    project.parse_file(
        "a.tsx",
        indoc! {r"
            import { Box } from '@panda/jsx';
            const el = <Box css={[{ color: 'red' }, { background: 'blue' }]} />;
        "},
    );
    assert_yaml_snapshot!(sorted_atoms(&project), @"
    - prop: background
      value: blue
      conditions: []
    - prop: color
      value: red
      conditions: []
    ");
}

fn padding_values(source: &str) -> Vec<String> {
    let mut project = create_project(json!({ "jsxFramework": "react" }));
    project.parse_file(
        "a.tsx",
        &format!("import {{ Box, styled }} from '@panda/jsx';\n{source}"),
    );
    let mut values: Vec<String> = project
        .atoms()
        .iter()
        .filter(|atom| atom.prop() == "padding")
        .filter_map(|atom| match atom.value() {
            pandacss_encoder::AtomValue::String(value) => Some(value.to_string()),
            _ => None,
        })
        .collect();
    values.sort();
    values
}

#[test]
fn jsx_css_prop_keeps_styles_under_a_layer_that_may_not_apply() {
    for source in [
        "const el = <Box css={[{ padding: '1px' }, on && { padding: '2px' }]} />",
        "const el = <Box css={[{ padding: '1px' }, on || { padding: '2px' }]} />",
        "const el = <Box css={[{ padding: '1px' }, on ?? { padding: '2px' }]} />",
        "const el = <Box css={[{ padding: '1px' }, on ? { padding: '2px' } : null]} />",
        "const el = <Box css={[{ padding: '1px' }, on ? { padding: '2px' } : extra]} />",
        "const el = <Box css={[{ padding: '1px' }, [on && { padding: '2px' }]]} />",
        "const el = <Box css={[{ padding: '1px' }, on && [{ padding: '2px' }]]} />",
        "const el = <Box padding='1px' css={on && { padding: '2px' }} />",
        "const el = <Box padding='1px' css={{ padding: on && '2px' }} />",
        "const el = <Box padding='1px' css={{ padding: on ? '2px' : undefined }} />",
        "const el = <Box padding='1px' css={{ ...(on && { padding: '2px' }) }} />",
        "const el = <Box padding='1px' css={{ ...(on ? { padding: '2px' } : {}) }} />",
        "const el = <Box padding='1px' {...(on && { css: { padding: '2px' } })} />",
        "const el = <Box padding='1px' {...(on ? (b ? { css: { padding: '2px' } } : {}) : {})} />",
        "const el = <Box padding='1px' css={{ ...(on || { padding: '2px' }) }} />",
        "const el = <Box css={[{ '&:hover': { padding: '1px' } }, { '&:hover': on && { padding: '2px' } }]} />",
        "const el = <Box css={[{ '&:hover': { padding: '1px' } }, { '&:hover': on ? { padding: '2px' } : { margin: '3px' } }]} />",
        "const layers = [{ padding: '1px' }, on && { padding: '2px' }]; const el = <Box css={layers} />",
        "const Card = styled('div', {}, { defaultProps: { css: [{ padding: '1px' }, on && { padding: '2px' }] } })",
    ] {
        assert_eq!(padding_values(source), ["1px", "2px"], "{source}");
    }
}

#[test]
fn jsx_css_prop_keeps_styles_under_a_conditional_layer_in_an_imported_list() {
    let fs = pandacss_fs::MemoryFileSystem::new();
    fs.add_file(
        "/proj/layers.ts".into(),
        b"export const layers = [{ padding: '1px' }, on && { padding: '2px' }];".to_vec(),
    );
    let mut project = create_project(json!({ "jsxFramework": "react" }))
        .with_cross_file(pandacss_extractor::CrossFileResolver::with_fs(fs.clone()));
    project.parse_file(
        "/proj/a.tsx",
        "import { Box } from '@panda/jsx'; import { layers } from './layers'; const el = <Box css={layers} />;",
    );
    assert_eq!(project.atoms().len(), 2);
}

// https://github.com/chakra-ui/panda/issues/4219
#[test]
fn jsx_css_prop_keeps_styles_under_a_nullish_value() {
    for source in [
        "const el = <Box padding='1px' css={{ padding: undefined }} />",
        "const el = <Box padding='1px' css={{ padding: null }} />",
        "const el = <Box css={[{ padding: '1px' }, { padding: undefined }]} />",
        "const el = <Box css={[{ '&:hover': { padding: '1px' } }, { '&:hover': { padding: undefined } }]} />",
        "const el = <Box css={[{ '&:hover': { padding: '1px' } }, { '&:hover': undefined }]} />",
    ] {
        assert_eq!(padding_values(source), ["1px"], "{source}");
    }
}

#[test]
fn nested_css_raw_keeps_the_styles_of_every_argument() {
    for source in [
        "css({ '&:hover': css.raw({ padding: '1px' }, { padding: '2px' }) })",
        "css({ '&:hover': { ...css.raw({ padding: '1px' }, { padding: '2px' }) } })",
        "css({ '&:hover': css.raw([{ padding: '1px' }, { padding: '2px' }]) })",
        "css({ '&:hover': css.raw({ padding: '1px' }, props.styles, { padding: '2px' }) })",
        "const styles = css.raw({ padding: '1px' }, { padding: '2px' }); css({ '&:hover': styles })",
    ] {
        let mut project = create_project(json!({}));
        project.parse_file(
            "a.ts",
            &format!("import {{ css }} from '@panda/css';\n{source}"),
        );
        assert_eq!(hover_paddings(&project), ["1px", "2px"], "{source}");
    }
}

#[test]
fn imported_css_raw_keeps_the_styles_of_every_argument() {
    for call in [
        "css.raw({ padding: '1px' }, { padding: '2px' })",
        "css.raw([{ padding: '1px' }, { padding: '2px' }])",
        "css.raw({ padding: '1px' }, on && { padding: '2px' })",
    ] {
        let fs = pandacss_fs::MemoryFileSystem::new();
        fs.add_file(
            "/proj/styles.ts".into(),
            format!("import {{ css }} from '@panda/css'; export const styles = {call};")
                .into_bytes(),
        );
        let mut project = create_project(json!({}))
            .with_cross_file(pandacss_extractor::CrossFileResolver::with_fs(fs));
        project.parse_file(
            "/proj/a.ts",
            "import { css } from '@panda/css'; import { styles } from './styles'; css({ '&:hover': styles });",
        );
        assert_eq!(hover_paddings(&project), ["1px", "2px"], "{call}");
    }
}

fn hover_paddings(project: &Project) -> Vec<String> {
    let mut values: Vec<String> = project
        .atoms()
        .iter()
        .filter(|atom| atom.prop() == "padding" && !atom.conditions().is_empty())
        .filter_map(|atom| match atom.value() {
            pandacss_encoder::AtomValue::String(value) => Some(value.to_string()),
            _ => None,
        })
        .collect();
    values.sort();
    values
}

#[test]
fn jsx_css_prop_drops_styles_a_later_layer_always_overrides() {
    for source in [
        "const el = <Box padding='1px' css={{ padding: '2px' }} />",
        "const el = <Box css={[{ padding: '1px' }, { padding: '2px' }]} />",
        "const el = <Box margin={on ? '3px' : '4px'} padding='1px' css={{ padding: '2px' }} />",
        "const el = <Box padding='1px' css={{ padding: '2px', margin: on ? '3px' : '4px' }} />",
        "const el = <Box padding='1px' css={{ padding: on || '2px' }} />",
        "const el = <Box padding='1px' css={{ padding: '2px', margin: on ?? '3px' }} />",
    ] {
        assert_eq!(padding_values(source), ["2px"], "{source}");
    }
}

#[test]
fn wildcard_css_prop_feeds_styles() {
    // `*Css` props (e.g. `inputCss`) are treated as nested style objects, the
    // same as the bare `css` prop.
    let mut project = create_project(json!({
        "jsxFramework": "react"
    }));
    project.parse_file(
        "a.tsx",
        indoc! {r"
            import { Box } from '@panda/jsx';
            const el = <Box inputCss={{ color: 'red' }} />;
        "},
    );
    assert_yaml_snapshot!(sorted_atoms(&project), @"
    - prop: color
      value: red
      conditions: []
    ");
}

#[test]
fn sva_with_unresolvable_spread_slots_infers_from_base() {
    // Ark UI pattern: `slots: [...anatomy.keys()]` — the spread source is a
    // non-foldable call, so the slots array can't resolve. The unresolvable
    // `slots` property is skipped, `base` survives, and slots infer from the
    // base keys so decomposition still produces atoms.
    let mut project = create_project(json!({}));
    project.parse_file(
        "tabs.tsx",
        indoc! {r"
            import { sva } from '@panda/css';
            sva({ slots: [...anatomy.keys()], base: { root: { color: 'red' }, trigger: { padding: '4px' } } });
        "},
    );
    assert_yaml_snapshot!(sorted_atoms(&project), @r"
    - prop: color
      value: red
      conditions: []
    - prop: padding
      value: 4px
      conditions: []
    ");
}

#[test]
fn recipes_iterator_yields_typed_recipe_per_call_site() {
    let mut project = create_project(json!({}));
    project.parse_file(
        "button.tsx",
        indoc! {r"
            import { cva } from '@panda/css';
            const button = cva({
              base: { color: 'red' },
              variants: { size: { sm: { fontSize: 12 } } },
            });
        "},
    );
    let recipes: Vec<_> = project
        .recipes()
        .map(|(file, _span, recipe)| (file.to_owned(), recipe.clone()))
        .collect();
    assert_yaml_snapshot!(recipes, @r"
    - - button.tsx
      - base:
          color: red
        variants:
          - name: size
            options:
              - key: sm
                style:
                  fontSize: 12
    ");
}

#[test]
fn config_theme_tokens_attach_token_dictionary() {
    use pandacss_encoder::AtomValue;

    let mut project = create_project(json!({
        "theme": {
            "tokens": {
                "colors": {
                    "red": {
                        "500": {
                            "value": "#ef4444"
                        }
                    }
                }
            }
        }
    }));
    project.parse_file(
        "fixture.tsx",
        indoc! {r"
            import { token } from '@panda/tokens';
            import { css } from '@panda/css';
            css({ color: token('colors.red.500') });
        "},
    );
    let color = project
        .atoms()
        .iter()
        .find(|a| a.prop() == "color")
        .expect("color atom");
    assert!(
        matches!(
            color.value(),
            AtomValue::Token { path, value }
                if &**path == "colors.red.500" && &**value == "#ef4444"
        ),
        "token() preserved identity and resolved value, got {:?}",
        color.value(),
    );
}

#[test]
fn complex_recipe_decomposes_into_many_atoms() {
    let mut project = create_project(json!({}));
    project.parse_file(
        "button.tsx",
        indoc! {r"
            import { cva } from '@panda/css';
            cva({
              base: { display: 'inline-flex', alignItems: 'center' },
              variants: {
                intent: {
                  primary: { background: 'blue', color: 'white' },
                  danger: { background: 'red', color: 'white' },
                },
                size: {
                  sm: { fontSize: 12 },
                  lg: { fontSize: 16 },
                },
              },
              compoundVariants: [
                { intent: 'danger', size: 'lg', css: { fontWeight: 'bold' } },
              ],
            });
        "},
    );
    assert_yaml_snapshot!(sorted_atoms(&project), @r#"
    - prop: alignItems
      value: center
      conditions: []
    - prop: background
      value: blue
      conditions: []
    - prop: background
      value: red
      conditions: []
    - prop: color
      value: white
      conditions: []
    - prop: display
      value: inline-flex
      conditions: []
    - prop: fontSize
      value: "12"
      conditions: []
    - prop: fontSize
      value: "16"
      conditions: []
    - prop: fontWeight
      value: bold
      conditions: []
    "#);
}

#[test]
fn jsx_factory_default_props_respect_disabled_shorthands() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "shorthands": false,
        "utilities": { "padding": { "shorthand": "p" } }
    }));

    let report = project.parse_file(
        "button.tsx",
        indoc! {r"
            import { styled } from '@panda/jsx';

            const Card = styled('div', { color: 'red' }, {
              defaultProps: { p: '4' },
            });
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r#"
    - prop: color
      value: red
      conditions: []
    - prop: p
      value: "4"
      conditions: []
    "#);
}

#[test]
fn a_jsx_style_prop_folds_a_fallback_run() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "utilities": { "color": { "className": "c" } }
    }));

    let report = project.parse_file(
        "app.tsx",
        indoc! {r"
            import { firstThatWorks } from '@panda/css';
            import { styled } from '@panda/jsx';

            export const El = () => (
              <styled.div color={firstThatWorks('oklch(60% 0.2 30)', 'red')} />
            );
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r#"
    - prop: color
      value: "firstThatWorks(oklch(60% 0.2 30), red)"
      conditions: []
    "#);
}

#[test]
fn a_jsx_css_prop_folds_a_nested_fallback_run() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "conditions": { "hover": "&:hover" },
        "utilities": { "color": { "className": "c" } }
    }));

    let report = project.parse_file(
        "app.tsx",
        indoc! {r"
            import { firstThatWorks } from '@panda/css';
            import { styled } from '@panda/jsx';

            export const El = () => (
              <styled.div css={{ _hover: { color: firstThatWorks('oklch(60% 0.2 30)', 'red') } }} />
            );
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @r#"
    - prop: color
      value: "firstThatWorks(oklch(60% 0.2 30), red)"
      conditions:
        - _hover
    "#);
}

#[test]
fn slot_recipe_parts_rendered_in_the_file_that_defines_them_emit_recipe_css() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "theme": {
            "slotRecipes": {
                "card": {
                    "className": "card",
                    "slots": ["root", "title"],
                    "base": { "root": { "borderWidth": "2px" }, "title": { "color": "red" } }
                }
            }
        }
    }));

    let report = project.parse_file(
        "card.tsx",
        indoc! {r"
            import { createSlotRecipeContext } from '@panda/jsx'
            import { card } from '@panda/recipes'

            const { withProvider, withContext } = createSlotRecipeContext(card)
            export const Card = { Root: withProvider('div', 'root'), Title: withContext('h2', 'title') }

            export const App = () => (
              <Card.Root>
                <Card.Title>x</Card.Title>
              </Card.Root>
            )
        "},
    );

    assert_eq!(report.jsx_usages, 2);
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @"
    base:
      - recipe: card
        slot: root
        className: card__root
        entries:
          - prop: borderWidth
            value: 2px
            conditions: []
      - recipe: card
        slot: title
        className: card__title
        entries:
          - prop: color
            value: red
            conditions: []
    variants: []
    atomic: []
    ");
}

#[test]
fn compiled_jsx_of_slot_recipe_parts_defined_in_the_same_file_emits_recipe_css() {
    let mut project = create_project(json!({
        "jsxFramework": "react",
        "theme": {
            "slotRecipes": {
                "card": {
                    "className": "card",
                    "slots": ["root", "title"],
                    "base": { "root": { "borderWidth": "2px" } }
                }
            }
        }
    }));

    let report = project.parse_file(
        "card.js",
        indoc! {r"
            import { jsx } from 'react/jsx-runtime'

            const Card = { Root: () => null }
            export const App = () => jsx(Card.Root, {})
        "},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(project.encoded_recipes().snapshot(), @"
    base:
      - recipe: card
        slot: root
        className: card__root
        entries:
          - prop: borderWidth
            value: 2px
            conditions: []
    variants: []
    atomic: []
    ");
}

#[test]
fn style_props_on_a_member_tag_with_a_local_root_feed_the_encoder() {
    let mut project = create_project(json!({ "jsxFramework": "react" }));

    let report = project.parse_file(
        "app.tsx",
        indoc! {r#"
            const Foo = { Bar: () => null }
            export const App = () => <Foo.Bar color="red" />
        "#},
    );

    assert_eq!(report.jsx_usages, 1);
    assert_yaml_snapshot!(sorted_atoms(&project), @"
    - prop: color
      value: red
      conditions: []
    ");
}
