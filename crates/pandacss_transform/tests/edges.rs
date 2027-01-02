//! Edge-case coverage for nested condition blocks, finite conditionals, and bailouts.

use super::common::{
    transform, transform_jsx, transform_jsx_patterns, transform_jsx_recipes,
    transform_jsx_shorthands, transform_jsx_slot_recipes, transform_jsx_with_peer_and_group_hover,
    transform_recipes,
};
use indoc::indoc;
use insta::assert_snapshot;

macro_rules! edge_snapshot {
    ($name:ident, $body:expr, @$snapshot:literal) => {
        #[test]
        fn $name() {
            let output = $body;
            assert!(output.changed, "bailed={}", output.bailed);
            assert!(!output.bailed, "unexpected bailout");
            assert_snapshot!(output.code, @$snapshot);
        }
    };
}

// --- nested condition combinations (JSX) ---

edge_snapshot!(
    jsx_dual_ternary_under_same_hover_block,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box _hover={{ color: a ? 'white' : 'black', bg: c ? 'gray' : 'white' }} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={(a ? "hover:color_white" : "hover:color_black") + " " + (c ? "hover:bg_gray" : "hover:bg_white")} />
);
"#
);

edge_snapshot!(
    jsx_top_level_and_nested_conditional_on_same_element,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box
                color={a ? 'red' : 'blue'}
                _hover={{ _dark: { color: b ? 'white' : 'black' } }}
              />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={(a ? "color_red" : "color_blue") + " " + (b ? "hover:dark:color_white" : "hover:dark:color_black")} />
);
"#
);

edge_snapshot!(
    jsx_static_and_conditional_under_same_condition_key,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box
                _hover={{
                  color: 'blue',
                  _dark: { color: isDark ? 'white' : 'black' },
                }}
              />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={isDark ? "hover:color_blue hover:dark:color_white" : "hover:color_blue hover:dark:color_black"} />
);
"#
);

edge_snapshot!(
    jsx_responsive_object_with_nested_hover_conditional,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box md={{ color: 'blue', _hover: { color: t ? 'white' : 'black' } }} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={t ? "md:color_blue md:hover:color_white" : "md:color_blue md:hover:color_black"} />
);
"#
);

edge_snapshot!(
    jsx_property_level_base_and_nested_conditional,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box color={{ base: 'red', _hover: { md: isWide ? 'blue' : 'green' } }} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={isWide ? "color_red hover:md:color_blue" : "color_red hover:md:color_green"} />
);
"#
);

edge_snapshot!(
    jsx_peer_hover_nested_conditional,
    transform_jsx_with_peer_and_group_hover(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box _peerHover={{ color: isActive ? 'red' : 'blue' }} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={isActive ? "peerHover:color_red" : "peerHover:color_blue"} />
);
"#
);

edge_snapshot!(
    jsx_group_hover_nested_conditional,
    transform_jsx_with_peer_and_group_hover(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box _groupHover={{ _dark: { color: isDark ? 'white' : 'black' } }} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={isDark ? "groupHover:dark:color_white" : "groupHover:dark:color_black"} />
);
"#
);

// --- css prop merging: the css prop wins over the style props beside it ---

edge_snapshot!(
    css_prop_overrides_a_style_prop_on_the_same_property,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color="red" css={{ color: 'blue' }} />;
        "#},
    ),
    @r#"export const el = <div className="color_blue" />;"#
);

edge_snapshot!(
    css_prop_and_style_props_on_different_properties_both_apply,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color="red" css={{ fontSize: '12px' }} />;
        "#},
    ),
    @r#"export const el = <div className="color_red fs_12px" />;"#
);

edge_snapshot!(
    css_prop_array_layers_left_to_right,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color="red" css={[{ color: 'blue' }, { color: 'green' }]} />;
        "#},
    ),
    @r#"export const el = <div className="color_green" />;"#
);

#[test]
fn css_prop_with_an_unknown_layer_stays_at_runtime() {
    for layer in [
        "on || { color: 'blue' }",
        "on ?? { color: 'blue' }",
        "on ? [{ color: 'green' }, b && { color: 'blue' }] : null",
        "on && [{ color: 'green' }, b && { color: 'blue' }]",
        "{ _hover: on || { color: 'blue' } }",
        "{ ...(on || { color: 'blue' }) }",
    ] {
        let element = format!("<Box css={{[{{ color: 'red' }}, {layer}]}} />");
        let output = transform_jsx(
            "src/app.tsx",
            &format!("import {{ Box }} from '@panda/jsx';\nexport const el = {element};"),
        );
        assert!(output.code.contains(&element), "{}", output.code);
    }
}

edge_snapshot!(
    css_prop_layers_that_set_the_same_property_keep_the_last_one,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box css={[{ color: 'red' }, a && { color: 'blue' }, b && { color: 'green' }]} />;
        "#},
    ),
    @r#"export const el = <div className={a ? (b ? "color_green" : "color_blue") : b ? "color_green" : "color_red"} />;"#
);

edge_snapshot!(
    css_prop_layer_overrides_a_base_repeated_by_another_layer,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box css={[{ color: 'red' }, a && { color: 'blue' }, b && { padding: '1' }]} />;
        "#},
    ),
    @r#"export const el = <div className={a ? (b ? "color_blue padding_1" : "color_blue") : b ? "color_red padding_1" : "color_red"} />;"#
);

edge_snapshot!(
    css_prop_layers_with_the_same_condition_keep_the_last_one,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box css={[a && { _hover: { color: 'blue' } }, b && { _hover: { color: 'green' } }]} />;
        "#},
    ),
    @r#"export const el = <div className={a ? (b ? "hover:color_green" : "hover:color_blue") : b ? "hover:color_green" : ""} />;"#
);

edge_snapshot!(
    css_prop_layer_replaces_a_responsive_value_from_another_layer,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box css={[a && { padding: { md: '2' } }, b && { padding: '3' }]} />;
        "#},
    ),
    @r#"export const el = <div className={a ? (b ? "padding_3" : "md:padding_2") : b ? "padding_3" : ""} />;"#
);

edge_snapshot!(
    css_prop_layers_keep_a_condition_separate_from_the_plain_property,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box css={[a && { _hover: { color: 'blue' } }, b && { color: 'green' }]} />;
        "#},
    ),
    @r#"export const el = <div className={(a ? "hover:color_blue" : "") + (b ? " color_green" : "")} />;"#
);

edge_snapshot!(
    independent_css_prop_layers_stay_separate,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box css={[{ margin: '1' }, a && { color: 'blue' }, b && { padding: '1' }]} />;
        "#},
    ),
    @r#"export const el = <div className={"margin_1" + (a ? " color_blue" : "") + (b ? " padding_1" : "")} />;"#
);

#[test]
fn css_prop_layers_past_the_combination_limit_stay_at_runtime() {
    let element = "<Box css={[a && { color: 'red' }, b && { color: 'blue' }, c && { color: 'green' }, d && { color: 'pink' }, e && { color: 'gray' }]} />";
    let output = transform_jsx(
        "src/app.tsx",
        &format!("import {{ Box }} from '@panda/jsx';\nexport const el = {element};"),
    );
    assert!(output.code.contains(element), "{}", output.code);
}

#[test]
fn css_prop_layer_with_an_inner_condition_stays_at_runtime() {
    for layer in [
        "open && { color: dark ? 'black' : 'blue' }",
        "open && { _hover: { color: dark ? 'black' : 'blue' } }",
        "open && { ...(dark && { color: 'black' }) }",
    ] {
        let element = format!("<Box css={{[{layer}]}} />");
        let output = transform_jsx(
            "src/app.tsx",
            &format!("import {{ Box }} from '@panda/jsx';\nexport const el = {element};"),
        );
        assert!(output.code.contains(&element), "{}", output.code);
    }
}

#[test]
fn css_prop_with_a_runtime_value_stays_at_runtime() {
    for element in [
        "<Box css={{ color: props.color, bg: 'red' }} />",
        "<Box css={[{ color: props.color }, { bg: 'red' }]} />",
        "<Box color=\"red\" css={{ color: 'blue', fontSize: size || '12px' }} />",
        "<Box css={{ _hover: { color: props.color ?? 'red' } }} />",
        "<Box color=\"red\" css={{ color: active && 'blue' }} />",
        "<Box css={{ ...(active && { color: props.color }), bg: 'red' }} />",
    ] {
        let output = transform_jsx(
            "src/app.tsx",
            &format!("import {{ Box }} from '@panda/jsx';\nexport const el = {element};"),
        );
        assert!(!output.changed, "{}", output.code);
    }
}

edge_snapshot!(
    css_prop_merges_into_a_nested_condition,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box _hover={{ color: 'red' }} css={{ _hover: { color: 'blue' } }} />;
        "#},
    ),
    @r#"export const el = <div className="hover:color_blue" />;"#
);

// `resolveStyleArgs` normalizes before `mergeProps`, so these are one key.
edge_snapshot!(
    css_prop_shorthand_collapses_the_longhand_beside_it,
    transform_jsx_shorthands(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box padding="4" css={{ p: '8' }} />;
        "#},
    ),
    @r#"export const el = <div className="p_8" />;"#
);

edge_snapshot!(
    style_prop_shorthand_collapses_the_css_prop_longhand,
    transform_jsx_shorthands(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box p="4" css={{ padding: '8' }} />;
        "#},
    ),
    @r#"export const el = <div className="p_8" />;"#
);

edge_snapshot!(
    falsy_css_prop_leaves_the_style_props_alone,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color="red" css={false} />;
        "#},
    ),
    @r#"export const el = <div className="color_red" />;"#
);

// A runtime branch can't merge into the base.
edge_snapshot!(
    conditional_css_prop_encodes_each_branch,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color="red" css={flag ? { color: 'blue' } : { color: 'green' }} />;
        "#},
    ),
    @r#"export const el = <div className={flag ? "color_blue" : "color_green"} />;"#
);

// --- recipe / pattern variant conditionals ---

// Recipe elements keep their tag and variant props, so an element carrying only
// conditional variants has nothing to fold. Patterns below lower completely.
#[test]
fn jsx_recipe_variant_conditionals_stay_on_the_element() {
    let source = indoc! {r#"
        import { Button } from '@acme/ui';
        export const el = (
          <Button
            size={isMobile ? 'sm' : 'lg'}
            visual={isPrimary ? 'solid' : 'outline'}
          />
        );
    "#};

    let output = transform_jsx_recipes("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

#[test]
fn jsx_recipe_spread_ternary_stays_at_runtime() {
    let source = indoc! {r#"
        import { Button } from '@acme/ui';
        export const el = <Button {...(isMobile ? { size: 'sm' } : { size: 'lg' })} />;
    "#};

    let output = transform_jsx_recipes("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

edge_snapshot!(
    jsx_slot_recipe_conditional_style_prop_folds,
    transform_jsx_slot_recipes(
        "src/app.tsx",
        indoc! {r#"
            import { Tabs } from '@acme/ui';
            export const el = (
              <Tabs.Trigger
                size="sm"
                _hover={{ _dark: { color: isDark ? 'white' : 'black' } }}
              />
            );
        "#},
    ),
    @r#"
import { Tabs } from '@acme/ui';
export const el = (
  <Tabs.Trigger size="sm" className={isDark ? "hover:dark:color_white" : "hover:dark:color_black"} />
);
"#
);

edge_snapshot!(
    jsx_pattern_default_values_with_two_conditionals,
    transform_jsx_patterns(
        "src/app.tsx",
        indoc! {r#"
            import { Row } from '@panda/jsx';
            export const el = <Row gap={isTight ? '2' : '8'} color={isDark ? 'red' : 'blue'} />;
        "#},
    ),
    @r#"export const el = <div className={isTight ? (isDark ? "color_red gap_2" : "color_blue gap_2") : isDark ? "color_red gap_8" : "color_blue gap_8"} />;"#
);

edge_snapshot!(
    jsx_pattern_default_value_fills_the_untouched_prop,
    transform_jsx_patterns(
        "src/app.tsx",
        indoc! {r#"
            import { Row } from '@panda/jsx';
            export const el = <Row color={isDark ? 'red' : 'blue'} />;
        "#},
    ),
    @r#"export const el = <div className={isDark ? "color_red gap_4" : "color_blue gap_4"} />;"#
);

#[test]
fn jsx_pattern_logical_and_on_defaulted_prop_stays_at_runtime() {
    let source = indoc! {r#"
        import { Row } from '@panda/jsx';
        export const el = <Row gap={isTight && '2'} />;
    "#};

    let output = transform_jsx_patterns("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

// Same shape for patterns: `<Stack />` still applies the pattern's own styles.
#[test]
fn jsx_pattern_and_spread_stays_at_runtime() {
    let source = indoc! {r#"
        import { Stack } from '@panda/jsx';
        export const el = <Stack {...(isStacked && { gap: '4' })} />;
    "#};

    let output = transform_jsx_patterns("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

// --- whole-arg object ternaries (css / recipe calls) ---

edge_snapshot!(
    css_whole_arg_object_ternary_with_nested_hover,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css(
              isPrimary
                ? { color: 'blue', _hover: { color: 'green' } }
                : { color: 'gray', _hover: { color: 'black' } },
            );
        "#},
    ),
    @r#"export const cls = isPrimary ? "color_blue hover:color_green" : "color_gray hover:color_black";"#
);

#[test]
fn recipe_whole_arg_object_ternary_emits_class_ternary() {
    let source = indoc! {r#"
        import { button } from '@panda/recipes';
        export const cls = button(isMobile ? { size: 'sm' } : { size: 'lg' });
    "#};

    let output = transform_recipes("src/button.tsx", source);

    assert!(output.changed);
    assert!(!output.bailed);
    assert_snapshot!(
        output.code,
        @r#"export const cls = "button" + " " + (isMobile ? "button--size_sm" : "button--size_lg");"#
    );
}

#[test]
fn recipe_object_arg_finite_variant_ternary_emits_class_ternary() {
    let source = indoc! {r#"
        import { button } from '@panda/recipes';
        export const cls = button({ size: isMobile ? 'sm' : 'lg' });
    "#};

    let output = transform_recipes("src/button.tsx", source);

    assert!(output.changed);
    assert!(!output.bailed);
    assert_snapshot!(
        output.code,
        @r#"export const cls = "button" + " " + (isMobile ? "button--size_sm" : "button--size_lg");"#
    );
}

// --- css vs jsx semantic pair for the same nested conditional ---

edge_snapshot!(
    css_nested_ternary_emits_all_branch_classes,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ _hover: { _dark: { color: isDark ? 'white' : 'black' } } });
        "#},
    ),
    @r#"export const cls = isDark ? "hover:dark:color_white" : "hover:dark:color_black";"#
);

edge_snapshot!(
    jsx_same_nested_ternary_emits_runtime_class_expression,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box _hover={{ _dark: { color: isDark ? 'white' : 'black' } }} />;
        "#},
    ),
    @r#"export const el = <div className={isDark ? "hover:dark:color_white" : "hover:dark:color_black"} />;"#
);

// --- bail / skip gallery (JSX) ---

#[test]
fn jsx_skips_logical_and_style_prop() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx';
        export const el = <Box color={isError && 'red'} />;
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

#[test]
fn jsx_skips_nested_logical_or_spread_under_hover() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx';
        export const el = <Box _hover={{ ...(on || { color: 'red' }) }} />;
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

#[test]
fn jsx_skips_logical_or_style_prop() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx';
        export const el = <Box color={props.color || 'blue'} />;
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

#[test]
fn jsx_skips_clsx_in_class_name() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx';
        export const el = <Box className={clsx('a', cond && 'b')} color="red" />;
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

#[test]
fn jsx_skips_template_literal_class_name() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx';
        export const el = <Box className={`foo ${x}`} color="red" />;
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

#[test]
fn jsx_skips_logical_or_class_name_with_static_style() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx';
        export const el = <Box className={props.className || 'default'} color="red" />;
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

#[test]
fn jsx_mixed_file_skips_bad_nested_sibling_keeps_good_element() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx';
        export const ok = <Box _hover={{ _dark: { color: a ? 'white' : 'black' } }} />;
        export const bad = <Box _hover={{ _dark: { color: props.color } }} />;
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(output.changed);
    assert!(!output.bailed);
    assert_snapshot!(output.code, @r#"
    import { Box } from '@panda/jsx';
    export const ok = <div className={a ? "hover:dark:color_white" : "hover:dark:color_black"} />;
    export const bad = <Box _hover={{ _dark: { color: props.color } }} />;
    "#
    );
}

#[test]
fn jsx_runtime_skips_logical_and_style_prop() {
    let source = indoc! {r#"
        import { jsx } from 'react/jsx-runtime';
        import { Box } from '@panda/jsx';

        export const el = jsx(Box, { color: isError && 'red', children: 'hi' });
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(!output.changed);
    assert!(!output.bailed);
    assert_eq!(output.code, source);
}

// --- property-level && ---

#[test]
fn css_property_logical_and_preserves_unknown_falsy_value() {
    let source = indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ color: isError && 'red' });
        "#};
    let output = transform("src/styles.tsx", source);
    assert!(!output.changed);
    assert_eq!(output.code, source);
}

edge_snapshot!(
    css_property_logical_and_with_static_sibling,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ color: isError && 'red', padding: '4px' });
        "#},
    ),
    @r#"
import { cx as __pcx } from '@pandacss-internal/css';
import { css } from '@panda/css';
export const cls = __pcx("padding_4px", css({ color: isError && 'red' }));
"#
);

#[test]
fn css_property_logical_and_under_hover() {
    let source = indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ _hover: { color: isError && 'red' } });
        "#};
    let output = transform("src/styles.tsx", source);
    assert!(!output.changed);
    assert_eq!(output.code, source);
}

edge_snapshot!(
    jsx_property_logical_and_under_hover,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color="blue" _hover={{ color: isError && 'red' }} />;
        "#},
    ),
    @r#"export const el = <div className={isError ? "color_blue hover:color_red" : "color_blue"} />;"#
);

edge_snapshot!(
    jsx_property_logical_and_under_hover_only,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box _hover={{ color: isError && 'red' }} />;
        "#},
    ),
    @r#"export const el = <div className={isError ? "hover:color_red" : ""} />;"#
);

// --- conditional spreads inside condition blocks ---

edge_snapshot!(
    css_nested_ternary_spread_under_hover,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ _hover: { ...(on ? { color: 'red' } : {}) } });
        "#},
    ),
    @r#"export const cls = on ? "hover:color_red" : "";"#
);

edge_snapshot!(
    css_nested_logical_and_spread_under_hover,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ _hover: { ...(on && { color: 'red' }) } });
        "#},
    ),
    @r#"export const cls = on ? "hover:color_red" : "";"#
);

edge_snapshot!(
    jsx_nested_ternary_spread_under_hover,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box _hover={{ ...(on ? { color: 'red' } : {}) }} />;
        "#},
    ),
    @r#"export const el = <div className={on ? "hover:color_red" : ""} />;"#
);

edge_snapshot!(
    jsx_nested_logical_and_spread_under_hover,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box _hover={{ ...(on && { color: 'red' }) }} />;
        "#},
    ),
    @r#"export const el = <div className={on ? "hover:color_red" : ""} />;"#
);

edge_snapshot!(
    jsx_nested_ternary_spread_under_hover_with_static_sibling,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box color="blue" _hover={{ padding: '4px', ...(on ? { color: 'red' } : {}) }} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={on ? "color_blue hover:color_red hover:padding_4px" : "color_blue hover:padding_4px"} />
);
"#
);

edge_snapshot!(
    css_nested_ternary_spread_under_hover_with_static_sibling,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ _hover: { padding: '4px', ...(on ? { color: 'red' } : {}) } });
        "#},
    ),
    @r#"export const cls = on ? "hover:color_red hover:padding_4px" : "hover:padding_4px";"#
);

edge_snapshot!(
    css_multi_prop_finite_ternary_with_nested_hover,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({
              color: isError ? 'red' : 'blue',
              _hover: { color: isDark ? 'white' : 'black' },
            });
        "#},
    ),
    @r#"export const cls = (isError ? "color_red" : "color_blue") + " " + (isDark ? "hover:color_white" : "hover:color_black");"#
);

edge_snapshot!(
    jsx_pattern_nested_conditional_style_prop,
    transform_jsx_patterns(
        "src/app.tsx",
        indoc! {r#"
            import { Stack } from '@panda/jsx';
            export const el = (
              <Stack
                gap={isCompact ? '2' : '4'}
                _hover={{ color: isDark ? 'white' : 'black' }}
              />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={(isCompact ? "gap_2" : "gap_4") + " " + (isDark ? "hover:color_white" : "hover:color_black")} />
);
"#
);

edge_snapshot!(
    jsx_parenthesized_condition_in_ternary_still_rewrites,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color={(isReady && isError) ? 'red' : 'blue'} />;
        "#},
    ),
    @r#"export const el = <div className={(isReady && isError) ? "color_red" : "color_blue"} />;"#
);

// --- responsive array inside nested conditions ---

edge_snapshot!(
    css_nested_responsive_array_under_condition,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({
              _hover: { _dark: { color: ['pink.100', 'pink.200'] } },
            });
        "#},
    ),
    @r#"export const cls = "hover:dark:color_pink.100 hover:dark:sm:color_pink.200";"#
);

#[test]
fn styled_call_syntax_is_marked_pure() {
    let source = indoc! {r#"
        import { styled } from '@panda/jsx';
        export const Card = styled('div', { color: 'red' });
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(output.changed);
    assert_snapshot!(output.code, @"
    import { styled } from '@panda/jsx';
    export const Card = /* @__PURE__ */ styled('div', { color: 'red' });
    ");
}

#[test]
fn styled_member_call_is_marked_pure() {
    let source = indoc! {r#"
        import { styled } from '@panda/jsx';
        export const Card = styled.div({ color: 'red' });
    "#};

    let output = transform_jsx("src/app.tsx", source);

    assert!(output.changed);
    assert_snapshot!(output.code, @"
    import { styled } from '@panda/jsx';
    export const Card = /* @__PURE__ */ styled.div({ color: 'red' });
    ");
}

// --- nested ternaries (property-level, not unioned false branch) ---

edge_snapshot!(
    css_nested_ternary_property_preserves_structure,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ color: isDark ? 'red' : isPrimary ? 'blue' : 'green' });
        "#},
    ),
    @r#"export const cls = isDark ? "color_red" : isPrimary ? "color_blue" : "color_green";"#
);

edge_snapshot!(
    jsx_nested_ternary_property_preserves_structure,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box color={isDark ? 'red' : isPrimary ? 'blue' : 'green'} />;
        "#},
    ),
    @r#"export const el = <div className={isDark ? "color_red" : isPrimary ? "color_blue" : "color_green"} />;"#
);

edge_snapshot!(
    css_object_valued_ternary_branches,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ color: isDark ? { base: 'white', _hover: 'gray' } : { base: 'black' } });
        "#},
    ),
    @r#"export const cls = isDark ? "color_white hover:color_gray" : "color_black";"#
);

edge_snapshot!(
    css_opacity_zero_branch_emits_both_arms,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ opacity: isHovered ? 1 : 0 });
        "#},
    ),
    @r#"export const cls = isHovered ? "opacity_1" : "opacity_0";"#
);

#[test]
fn css_property_dynamic_logical_or_bails() {
    let source = indoc! {r#"
        import { css } from '@panda/css';
        export const cls = css({ color: maybeColor || 'gray' });
    "#};
    let output = transform("src/styles.tsx", source);
    assert!(!output.changed);
    assert_eq!(output.code, source);
}

#[test]
fn css_unparseable_ternary_branch_bails() {
    let source = indoc! {r#"
        import { css } from '@panda/css';
        export const cls = css({ color: dark ? maybeFn() : 'black' });
    "#};
    let output = transform("src/styles.tsx", source);
    assert!(!output.changed);
    assert_eq!(output.code, source);
}

edge_snapshot!(
    css_spread_wins_over_static_same_key,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ padding: '0', ...(unk ? { padding: '1' } : { padding: '2' }) });
        "#},
    ),
    @r#"export const cls = unk ? "padding_1" : "padding_2";"#
);

// --- ternaries inside arrays and spreads ---

edge_snapshot!(
    css_responsive_array_slot_ternary,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ padding: [isWide ? '8px' : '4px', '16px'] });
        "#},
    ),
    @r#"export const cls = isWide ? "padding_8px sm:padding_16px" : "padding_4px sm:padding_16px";"#
);

edge_snapshot!(
    css_raw_ident_ternary_spread_both_arms,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            const primary = css.raw({ color: 'red', padding: '8px' });
            const secondary = css.raw({ color: 'blue', padding: '4px' });
            export const cls = css({ ...(isActive ? primary : secondary) });
        "#},
    ),
    @r#"
const primary = { color: 'red', padding: '8px' };
const secondary = { color: 'blue', padding: '4px' };
export const cls = isActive ? "color_red padding_8px" : "color_blue padding_4px";
"#
);

edge_snapshot!(
    css_nested_const_object_spread_preserves_conditionals,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            const styles = {
              _hover: {
                ...(isActive ? { color: 'red' } : { color: 'blue' }),
              },
            };
            export const cls = css({ ...styles });
        "#},
    ),
    @r#"
const styles = {
  _hover: {
    ...(isActive ? { color: 'red' } : { color: 'blue' }),
  },
};
export const cls = isActive ? "hover:color_red" : "hover:color_blue";
"#
);

edge_snapshot!(
    jsx_css_prop_conditional_keeps_static_sibling,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box css={{ color: isDark ? 'white' : 'black', marginTop: '4px' }} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={isDark ? "color_white margin-top_4px" : "color_black margin-top_4px"} />
);
"#
);

edge_snapshot!(
    jsx_sprinkles_object_or_string_ternary,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box color={isDark ? { base: 'white', _hover: 'gray' } : 'black'} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={isDark ? "color_white hover:color_gray" : "color_black"} />
);
"#
);

// --- arrays, member access, and css.raw spreads ---

edge_snapshot!(
    jsx_array_whole_arm_ternary,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = <Box padding={hasIcon ? ['0'] : ['4']} />;
        "#},
    ),
    @r#"export const el = <div className={hasIcon ? "padding_0" : "padding_4"} />;"#
);

edge_snapshot!(
    jsx_array_mid_slot_ternary,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box padding={[2, verticallyCondensed ? 2 : 3, 4]} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={verticallyCondensed ? "padding_2 md:padding_4 sm:padding_2" : "padding_2 md:padding_4 sm:padding_3"} />
);
"#
);

edge_snapshot!(
    css_array_mid_slot_ternary,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            export const cls = css({ padding: [2, condensed ? 2 : 3, 4] });
        "#},
    ),
    @r#"export const cls = condensed ? "padding_2 md:padding_4 sm:padding_2" : "padding_2 md:padding_4 sm:padding_3";"#
);

edge_snapshot!(
    css_member_hop_preserves_nested_conditional,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            const styles = {
              hover: {
                color: isActive ? 'red' : 'blue',
              },
            };
            export const cls = css({ ...styles.hover });
        "#},
    ),
    @r#"
const styles = {
  hover: {
    color: isActive ? 'red' : 'blue',
  },
};
export const cls = isActive ? "color_red" : "color_blue";
"#
);

edge_snapshot!(
    css_nested_member_under_condition_key,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            const styles = {
              hover: {
                ...(isActive ? { color: 'red' } : { color: 'blue' }),
              },
            };
            export const cls = css({ _hover: styles.hover });
        "#},
    ),
    @r#"
const styles = {
  hover: {
    ...(isActive ? { color: 'red' } : { color: 'blue' }),
  },
};
export const cls = isActive ? "hover:color_red" : "hover:color_blue";
"#
);

edge_snapshot!(
    css_raw_ab_with_static_siblings_and_nested_hover,
    transform(
        "src/styles.tsx",
        indoc! {r#"
            import { css } from '@panda/css';
            const primary = css.raw({ backgroundColor: 'blue', color: 'white' });
            const secondary = css.raw({ backgroundColor: 'gray', color: 'black' });
            export const cls = css({
              padding: '8px',
              ...(variant === 'primary' ? primary : secondary),
              _hover: {
                ...(variant === 'primary' ? primary : {}),
                opacity: 0.9,
              },
            });
        "#},
    ),
    @r#"
const primary = { backgroundColor: 'blue', color: 'white' };
const secondary = { backgroundColor: 'gray', color: 'black' };
export const cls = "padding_8px hover:opacity_0.9" + " " + (variant === 'primary' ? "background-color_blue color_white" : "background-color_gray color_black") + (variant === 'primary' ? " hover:background-color_blue hover:color_white" : "");
"#
);

edge_snapshot!(
    jsx_sprinkles_responsive_object_ternary,
    transform_jsx(
        "src/app.tsx",
        indoc! {r#"
            import { Box } from '@panda/jsx';
            export const el = (
              <Box color={isShown ? { base: 'white', md: 'gray' } : 'black'} />
            );
        "#},
    ),
    @r#"
export const el = (
  <div className={isShown ? "color_white md:color_gray" : "color_black"} />
);
"#
);
