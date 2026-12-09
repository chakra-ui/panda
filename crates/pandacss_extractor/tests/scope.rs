//! Same-file binding resolution: identifiers, member access, destructuring,
//! shadowing, and pure helper calls.

use crate::common::{panda_config, panda_jsx_config};
use indoc::indoc;
use insta::{assert_snapshot, assert_yaml_snapshot};
use pandacss_extractor::{ExtractUsage, extract};

fn run(source: &str) -> ExtractUsage {
    extract(source, "fixture.tsx", &panda_config())
}

fn run_jsx(source: &str) -> ExtractUsage {
    extract(source, "fixture.tsx", &panda_jsx_config())
}

// --- identifier reference resolution ---

#[test]
fn const_string_identifier_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const w = '5px';
        css({ width: w });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - width: 5px
      span:
        start: 51
        end: 68
    ");
}

#[test]
fn const_object_identifier_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const styles = { color: 'red', padding: '4px' };
        css(styles);
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
          padding: 4px
      span:
        start: 83
        end: 94
    ");
}

#[test]
fn chained_identifiers_resolve_transitively() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const w = '5px';
        const styles = { width: w };
        css(styles);
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - width: 5px
      span:
        start: 80
        end: 91
    ");
}

#[test]
fn chained_css_raw_spreads_resolve_transitively() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const sharedStyles = css.raw({
          fontFamily: 'sans-serif',
          lineHeight: 1.5
        })
        export const buttonStyles = css.raw({
          ...sharedStyles,
          padding: '8px 16px',
          borderRadius: '4px'
        })
        const button = css({
          ...buttonStyles,
          backgroundColor: 'blue.500',
          _hover: {
            ...buttonStyles,
            backgroundColor: 'blue.600'
          }
        })
    "};
    let calls = run(src).calls;
    let last = calls.last().expect("final css() call");
    assert_yaml_snapshot!(last.data, @"
    - fontFamily: sans-serif
      lineHeight: 1.5
      padding: 8px 16px
      borderRadius: 4px
      backgroundColor: blue.500
      _hover:
        fontFamily: sans-serif
        lineHeight: 1.5
        padding: 8px 16px
        borderRadius: 4px
        backgroundColor: blue.600
    ");
}

#[test]
fn css_raw_spread_in_cva_base_folds() {
    let src = indoc! {r"
        import { css, cva } from '@panda/css';
        const baseStyles = css.raw({ display: 'flex', alignItems: 'center', gap: '2' });
        const button = cva({
          base: { ...baseStyles, padding: '2', borderRadius: 'md' },
          variants: { size: { sm: { fontSize: 'sm' }, lg: { fontSize: 'lg' } } }
        });
    "};
    let calls = run(src).calls;
    let recipe = calls.iter().find(|c| c.name == "cva").expect("cva call");
    assert_yaml_snapshot!(recipe.data, @r#"
    - base:
        display: flex
        alignItems: center
        gap: "2"
        padding: "2"
        borderRadius: md
      variants:
        size:
          sm:
            fontSize: sm
          lg:
            fontSize: lg
    "#);
}

#[test]
fn css_raw_spread_in_arbitrary_selectors_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const resetStyles = css.raw({ margin: 0, padding: 0, boxSizing: 'border-box' });
        const listStyles = css({
          ...resetStyles,
          listStyle: 'none',
          '& li': {
            ...resetStyles,
            display: 'block',
            '&:hover': { ...resetStyles, background: 'gray.50' }
          },
          '[data-selected]': { ...resetStyles, fontWeight: 'bold' }
        });
    "};
    let calls = run(src).calls;
    let last = calls.last().expect("final css() call");
    assert_yaml_snapshot!(last.data, @r#"
    - margin: 0
      padding: 0
      boxSizing: border-box
      listStyle: none
      "& li":
        margin: 0
        padding: 0
        boxSizing: border-box
        display: block
        "&:hover":
          margin: 0
          padding: 0
          boxSizing: border-box
          background: gray.50
      "[data-selected]":
        margin: 0
        padding: 0
        boxSizing: border-box
        fontWeight: bold
    "#);
}

#[test]
fn let_unmutated_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        let color = 'red';
        css({ color });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 53
        end: 67
    ");
}

#[test]
fn let_mutated_drops_resolution() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        let color = 'red';
        color = 'blue';
        css({ color });
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "mutated `let` must not extract; got {calls:#?}"
    );
}

#[test]
fn var_unmutated_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        var color = 'red';
        css({ color });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 53
        end: 67
    ");
}

// --- shorthand property assignment ---

#[test]
fn shorthand_property_resolves_via_resolver() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const color = 'red';
        css({ color, padding: '4px' });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
          padding: 4px
      span:
        start: 55
        end: 85
    ");
}

// --- property access ---

#[test]
fn static_member_access_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tokens = { colors: { red: '#f00' } };
        css({ color: tokens.colors.red });
    "};
    assert_yaml_snapshot!(run(src).calls, @r##"
    - category: css
      name: css
      alias: css
      data:
        - color: "#f00"
      span:
        start: 78
        end: 111
    "##);
}

#[test]
fn missing_member_drops_call() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tokens = { colors: { red: '#f00' } };
        css({ color: tokens.colors.blue });
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "missing member should not yield a partial call: {calls:#?}"
    );
}

// --- element / computed access ---

#[test]
fn computed_string_key_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const colors = { red: '#f00', blue: '#00f' };
        css({ color: colors['red'] });
    "};
    assert_yaml_snapshot!(run(src).calls, @r##"
    - category: css
      name: css
      alias: css
      data:
        - color: "#f00"
      span:
        start: 80
        end: 109
    "##);
}

#[test]
fn computed_identifier_key_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const colors = { red: '#f00' };
        const key = 'red';
        css({ color: colors[key] });
    "};
    assert_yaml_snapshot!(run(src).calls, @r##"
    - category: css
      name: css
      alias: css
      data:
        - color: "#f00"
      span:
        start: 85
        end: 112
    "##);
}

#[test]
fn computed_style_object_key_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const prop = 'color';
        css({ [prop]: 'red' });
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_snapshot!(serde_json::to_string_pretty(&json).unwrap(), @r#"
    {
      "color": "red"
    }
    "#);
}

#[test]
fn computed_style_object_key_resolves_inside_condition() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const condition = '_hover';
        const prop = 'color';
        css({ [condition]: { [prop]: 'red' } });
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_snapshot!(serde_json::to_string_pretty(&json).unwrap(), @r#"
    {
      "_hover": {
        "color": "red"
      }
    }
    "#);
}

#[test]
fn array_numeric_index_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const sizes = ['4px', '8px', '12px'];
        css({ padding: sizes[1] });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - padding: 8px
      span:
        start: 72
        end: 98
    ");
}

#[test]
fn inline_array_literal_numeric_index_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        css({ color: ['red', 'blue'][0] });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 34
        end: 68
    ");
}

#[test]
fn inline_array_literal_indexed_by_identifier_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const i = 1;
        css({ color: ['red', 'blue'][i] });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: blue
      span:
        start: 47
        end: 81
    ");
}

#[test]
fn array_string_numeric_index_resolves() {
    // A string index that names a numeric position (`"1"`) reads the element.
    let src = indoc! {r#"
        import { css } from '@panda/css';
        css({ color: ['red', 'blue']["1"] });
    "#};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: blue
      span:
        start: 34
        end: 70
    ");
}

#[test]
fn inline_object_literal_element_access_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        css({ color: ({ a: 'red' })['a'] });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 34
        end: 69
    ");
}

#[test]
fn element_access_with_concatenated_key_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const m = { ab: 'red' };
        css({ color: m['a' + 'b'] });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 59
        end: 87
    ");
}

#[test]
fn element_access_with_template_key_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const m = { ab: 'red' };
        css({ color: m[`a${'b'}`] });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 59
        end: 87
    ");
}

#[test]
fn element_access_with_key_from_another_object_resolves() {
    // The access key is itself a member access (`w.k` -> "a").
    let src = indoc! {r"
        import { css } from '@panda/css';
        const m = { a: 'red' };
        const w = { k: 'a' };
        css({ color: m[w.k] });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 80
        end: 102
    ");
}

// --- destructuring ---

#[test]
fn object_destructure_resolves_member() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tokens = { color: 'red', padding: '4px' };
        const { color } = tokens;
        css({ color });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 109
        end: 123
    ");
}

#[test]
fn object_destructure_with_rename_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tokens = { primary: 'red' };
        const { primary: color } = tokens;
        css({ color });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 104
        end: 118
    ");
}

#[test]
fn object_destructure_rest_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tokens = { color: 'red', padding: '4px', margin: '8px' };
        const { color, ...space } = tokens;
        css(space);
    "};
    assert_yaml_snapshot!(run(src).calls, @r"
    - category: css
      name: css
      alias: css
      data:
        - padding: 4px
          margin: 8px
      span:
        start: 134
        end: 144
    ");
}

#[test]
fn object_destructure_computed_key_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tokens = { primary: 'red' };
        const key = 'primary';
        const { [key]: color } = tokens;
        css({ color });
    "};
    assert_yaml_snapshot!(run(src).calls, @r"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 125
        end: 139
    ");
}

#[test]
fn array_destructure_resolves_index() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const sizes = ['4px', '8px'];
        const [small, medium] = sizes;
        css({ padding: medium });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - padding: 8px
      span:
        start: 95
        end: 119
    ");
}

// --- spread merging via resolved sources ---

#[test]
fn object_spread_of_local_identifier_resolves() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const base = { color: 'red' };
        css({ ...base, padding: '4px' });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
          padding: 4px
      span:
        start: 65
        end: 97
    ");
}

#[test]
fn object_alias_chain_resolves_whole_object() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const base = { color: 'red' };
        const button = base;
        const primary = button;
        css(primary);
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_snapshot!(serde_json::to_string_pretty(&json).unwrap(), @r#"
    {
      "color": "red"
    }
    "#);
}

// --- function parameter shadowing ---

#[test]
fn function_parameter_shadows_css_import() {
    // The local `css` parameter is *not* the import. Even though the name
    // matches a Panda alias, scope says it's a local — drop the extraction.
    let src = indoc! {r"
        import { css } from '@panda/css';
        function f(css) {
          css({ color: 'red' });
        }
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "shadowed import must not extract: {calls:#?}"
    );
}

#[test]
fn arrow_parameter_shadows_css_import() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const f = (css) => css({ color: 'red' });
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "arrow-param shadow must not extract: {calls:#?}"
    );
}

#[test]
fn block_scoped_const_shadows_outer() {
    // Inner `css` is a local const, not the import.
    let src = indoc! {r"
        import { css } from '@panda/css';
        {
          const css = (x: any) => x;
          css({ color: 'red' });
        }
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "block-scoped shadow must not extract: {calls:#?}"
    );
}

#[test]
fn shadowed_call_does_not_block_outer_call() {
    // Outer `css(...)` is the import; inner one is shadowed. Only the
    // outer should extract.
    let src = indoc! {r"
        import { css } from '@panda/css';
        css({ padding: '4px' });
        function f(css) {
          css({ color: 'red' });
        }
    "};
    assert_yaml_snapshot!(run(src).calls, @r#"
    - category: css
      name: css
      alias: css
      data:
        - padding: 4px
      span:
        start: 34
        end: 57
    "#);
}

// --- JSX scope behavior ---

#[test]
fn jsx_attribute_resolves_identifier() {
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        const w = '5px';
        const el = <Box width={w} />;
    "};
    assert_yaml_snapshot!(run_jsx(src).jsx, @"
    - category: jsx
      kind: component
      name: Box
      alias: Box
      data:
        width: 5px
      span:
        start: 62
        end: 79
    ");
}

#[test]
fn jsx_spread_of_local_identifier_resolves() {
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        const base = { color: 'red' };
        const el = <Box {...base} padding='4px' />;
    "};
    assert_yaml_snapshot!(run_jsx(src).jsx, @"
    - category: jsx
      kind: component
      name: Box
      alias: Box
      data:
        color: red
        padding: 4px
      span:
        start: 76
        end: 107
    ");
}

#[test]
fn jsx_tag_shadowed_by_param_is_not_extracted() {
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        function f(Box: any) {
          return <Box color='red' />;
        }
    "};
    let jsx = run_jsx(src).jsx;
    assert!(
        jsx.is_empty(),
        "shadowed JSX tag must not extract: {jsx:#?}"
    );
}

#[test]
fn jsx_member_tag_shadowed_by_param_is_not_extracted() {
    let src = indoc! {r"
        import { styled } from '@panda/jsx';
        function f(styled: any) {
          return <styled.div color='red' />;
        }
    "};
    let jsx = run_jsx(src).jsx;
    assert!(
        jsx.is_empty(),
        "shadowed JSX member tag must not extract: {jsx:#?}"
    );
}

// --- caching / cycle safety ---

#[test]
fn self_referential_const_does_not_panic() {
    // `const a = a` is a TDZ error in JS, but oxc still parses it. Our
    // resolver must not infinite-loop or panic — it should drop the call.
    let src = indoc! {r"
        import { css } from '@panda/css';
        const a = a;
        css({ color: a });
    "};
    let _ = run(src); // just confirm no panic; assertion on output is not the point
}

#[test]
fn cyclic_idents_drop_safely() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const a = b;
        const b = a;
        css({ color: a });
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "cyclic idents must drop, not infinite-loop: {calls:#?}"
    );
}

// --- ts-evaluator parity scenarios ---

#[test]
fn binary_with_identifier_operand_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const n = 4;
        css({ padding: n + 'px' });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - padding: 4px
      span:
        start: 47
        end: 73
    ");
}

#[test]
fn template_literal_with_identifier_interpolation_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const n = 4;
        css({ padding: `${n}px` });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - padding: 4px
      span:
        start: 47
        end: 73
    ");
}

#[test]
fn template_literal_with_member_interpolation_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const o = { p: 'red' };
        css({ color: `${o.p}` });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 58
        end: 82
    ");
}

// --- pure call folding ---

#[test]
fn local_function_call_return_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const f = () => 'red';
        css({ color: f() });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 57
        end: 76
    ");
}

#[test]
fn iife_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        css({ color: (() => 'red')() });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: red
      span:
        start: 34
        end: 65
    ");
}

#[test]
fn local_function_declaration_call_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function getColor() {
          return 'yellow.700';
        }
        css({ color: getColor() });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: yellow.700
      span:
        start: 81
        end: 107
    ");
}

#[test]
fn pure_helper_param_template_folds_as_computed_key() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const groupHover = (name: string) => `.${name}:is(:hover, [data-hover]) &`;
        css({ [groupHover('cool')]: { color: 'red' } });
    "};
    assert_yaml_snapshot!(run(src).calls, @r#"
    - category: css
      name: css
      alias: css
      data:
        - ".cool:is(:hover, [data-hover]) &":
            color: red
      span:
        start: 110
        end: 157
    "#);
}

#[test]
fn pure_helper_array_index_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const pickSecond = (arr: string[]) => arr[1];
        const colors = ['never', 'purple.900'];
        css({ color: pickSecond(colors) });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: purple.900
      span:
        start: 120
        end: 154
    ");
}

#[test]
fn pure_helper_boolean_index_does_not_fold() {
    // Mirrors `literal.rs`'s `computed_member_to_literal`: `obj[true]` is
    // valid JS but not real Panda usage, so it drops instead of coercing the
    // boolean to a string key — the pure-fn body evaluator shares this rule
    // via `literal_to_property_key` rather than the looser `coerce_to_string`.
    let src = indoc! {r"
        import { css } from '@panda/css';
        const pick = (flag: boolean) => ({ true: 'red', false: 'blue' })[flag];
        css({ color: pick(true) });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn impure_math_random_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const pick = (arr: string[]) => arr[Math.floor(Math.random() * arr.length)];
        css({ color: pick(['a', 'b']) });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn pure_helper_object_return_spreads_into_css() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const getColorConfig = () => ({ color: 'teal.600', backgroundColor: 'teal.650' });
        css({ ...getColorConfig(), padding: '4px' });
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_eq!(json["color"], "teal.600");
    assert_eq!(json["backgroundColor"], "teal.650");
    assert_eq!(json["padding"], "4px");
}

#[test]
fn pure_helper_object_return_spreads_into_jsx() {
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        const getColorConfig = () => ({ color: 'teal.600', backgroundColor: 'teal.650' });
        const el = <Box {...getColorConfig()} padding='4px' />;
    "};
    let json = serde_json::to_value(&run_jsx(src).jsx[0].data).unwrap();
    assert_eq!(json["color"], "teal.600");
    assert_eq!(json["backgroundColor"], "teal.650");
    assert_eq!(json["padding"], "4px");
}

#[test]
fn pure_helper_body_object_spread_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const base = { color: 'red' };
        const getStyles = () => ({ ...base, padding: '20px' });
        css({ ...getStyles(), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red
    padding: 20px
    margin: 8px
    ");
}

#[test]
fn pure_helper_spreads_a_param_object() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const withPadding = (base: object) => ({ ...base, padding: '20px' });
        css(withPadding({ color: 'red' }));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red
    padding: 20px
    ");
}

#[test]
fn pure_helper_conditional_spread_folds_both_ways() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tone = (on: boolean) => ({ ...(on && { color: 'red' }), padding: '4px' });
        css(tone(true));
        css(tone(false));
    "};
    let calls = run(src).calls;
    assert_yaml_snapshot!(calls[0].data[0], @"
    color: red
    padding: 4px
    ");
    assert_yaml_snapshot!(calls[1].data[0], @"padding: 4px");
}

#[test]
fn pure_helper_string_spread_does_not_fold() {
    // Spreading a string yields index keys in JS; that is not a style object.
    let src = indoc! {r"
        import { css } from '@panda/css';
        const chars = (value: string) => ({ ...value });
        css({ ...chars('ab'), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn pure_helper_local_const_folds() {
    let src = indoc! {r#"
        import { css } from '@panda/css';
        function withLocal(color: string) {
          const rule = { color };
          return { "& .local": rule };
        }
        css({ ...withLocal("red"), "& .literal": { color: "green" } });
    "#};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @r#"
    "& .local":
      color: red
    "& .literal":
      color: green
    "#);
}

#[test]
fn pure_helper_arrow_block_with_locals_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const card = (tone: string) => {
          const border = `1px solid ${tone}`;
          return { border, color: tone };
        };
        css(card('red'));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    border: 1px solid red
    color: red
    ");
}

#[test]
fn pure_helper_chained_and_typed_locals_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          const shade: string = `${tone}.500`;
          const rule: { color: string } = { color: shade };
          return { '& .card': rule };
        }
        css(card('red'));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @r#"
    "& .card":
      color: red.500
    "#);
}

#[test]
fn pure_helper_let_local_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          let rule = { color: tone };
          return rule;
        }
        css(card('red'));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"color: red");
}

#[test]
fn pure_helper_returning_undefined_folds_like_inline() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const withUndefined = (color: string) => ({ color, outline: undefined });
        css(withUndefined('green.500'));
        css({ color: 'green.500', outline: undefined });
    "};
    let calls = run(src).calls;
    assert_eq!(
        serde_json::to_value(&calls[0].data[0]).unwrap(),
        serde_json::to_value(&calls[1].data[0]).unwrap()
    );
    assert_yaml_snapshot!(calls[0].data[0], @r"
    color: green.500
    outline: ~
    ");
}

#[test]
fn pure_helper_local_named_undefined_stays_open() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function tone(undefined: string) {
          return { color: undefined };
        }
        css(tone('red'));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"color: red");
}

#[test]
fn pure_helper_local_shadows_an_outer_binding() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const color = 'blue';
        function card(tone: string) {
          const color = tone;
          return { color };
        }
        css(card('red'));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"color: red");
}

#[test]
fn pure_helper_var_local_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          var rule = { color: tone };
          return rule;
        }
        css({ ...card('red'), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn pure_helper_local_without_initializer_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          let rule;
          return { color: tone };
        }
        css({ ...card('red'), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn pure_helper_destructured_local_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(options: { tone: string; size?: string }) {
          const { tone, size = 'sm' } = options;
          return { color: tone, fontSize: size };
        }
        css(card({ tone: 'red' }));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red
    fontSize: sm
    ");
}

#[test]
fn pure_helper_statement_before_return_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        css({ ...card('red'), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn pure_helper_reassigned_let_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          let color = tone;
          color = 'blue';
          return { color };
        }
        css({ ...card('red'), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn pure_helper_default_and_multi_args_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tone = (base: string, shade: string = '500') => `${base}.${shade}`;
        css({ color: tone('purple'), bg: tone('blue', '700') });
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_eq!(json["color"], "purple.500");
    assert_eq!(json["bg"], "blue.700");
}

#[test]
fn pure_helper_local_alias_does_not_fold() {
    // `g` aliases `f`; lookup only lowers direct arrow/function initializers.
    let src = indoc! {r"
        import { css } from '@panda/css';
        const f = () => 'red';
        const g = f;
        css({ color: g() });
    "};
    assert!(
        run(src).calls.is_empty(),
        "aliased pure callable should not fold yet"
    );
}

#[test]
fn nested_pure_call_in_body_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const inner = () => 'red';
        const outer = () => inner();
        css({ color: outer() });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"color: red");
}

#[test]
fn nested_pure_call_passes_params_through() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const rule = (color: string) => ({ color });
        const card = (tone: string) => ({ '& .card': rule(tone), '& .badge': rule(`${tone}.700`) });
        css(card('red'));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @r#"
    "& .card":
      color: red
    "& .badge":
      color: red.700
    "#);
}

#[test]
fn nested_pure_call_in_a_local_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function rule(color: string) {
          return { color };
        }
        function card(tone: string) {
          const base = rule(tone);
          return { ...base, padding: '4px' };
        }
        css(card('red'));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red
    padding: 4px
    ");
}

#[test]
fn nested_unknown_call_in_body_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        import { lookup } from 'somewhere';
        const card = (tone: string) => ({ color: lookup(tone) });
        css({ ...card('red'), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn recursive_pure_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const depth = (n: number): string => (n > 0 ? depth(n - 1) : 'red');
        const ping = (n: number): string => (n > 0 ? pong(n - 1) : 'red');
        const pong = (n: number): string => ping(n);
        css({ color: depth(2), bg: ping(2), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn object_entries_factory_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const pickKey = () => Object.entries({ color: 'red' }).map(([k]) => k)[0];
        css({ color: pickKey() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn rest_param_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const first = (...xs: string[]) => xs[0];
        css({ color: first('red', 'blue') });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn member_callee_pure_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const helpers = { getColor: () => 'red' };
        css({ color: helpers.getColor() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn optional_pure_call_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const f = () => 'red';
        css({ color: f?.() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn spread_args_pure_call_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const f = (a: string) => a;
        const args = ['red'] as const;
        css({ color: f(...args) });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn async_pure_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const f = async () => 'red';
        css({ color: f() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn destructured_param_helper_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const f = ({ color }: { color: string }) => color;
        css({ color: f({ color: 'red' }) });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"color: red");
}

#[test]
fn destructured_param_renames_and_defaults_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const text = ({ tone: color, size = 'md' }: { tone: string; size?: string }) => ({ color, fontSize: size });
        css(text({ tone: 'red' }));
        css(text({ tone: 'blue', size: 'lg' }));
    "};
    let calls = run(src).calls;
    assert_yaml_snapshot!(calls[0].data[0], @"
    color: red
    fontSize: md
    ");
    assert_yaml_snapshot!(calls[1].data[0], @"
    color: blue
    fontSize: lg
    ");
}

#[test]
fn destructured_param_with_a_default_object_folds_without_args() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const text = ({ size = 'md' }: { size?: string } = {}) => ({ fontSize: size });
        css(text());
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"fontSize: md");
}

#[test]
fn nested_destructured_param_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const text = ({ colors: { fg, bg = 'white' } }: { colors: { fg: string; bg?: string } }) => ({ color: fg, bg });
        css(text({ colors: { fg: 'red' } }));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red
    bg: white
    ");
}

#[test]
fn destructured_default_reads_an_earlier_binding() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const card = ({ tone, border = tone }: { tone: string; border?: string }) => ({ color: tone, borderColor: border });
        css(card({ tone: 'red' }));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red
    borderColor: red
    ");
}

#[test]
fn destructured_missing_key_is_undefined() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const text = ({ tone, size }: { tone: string; size?: string }) => ({ color: tone, fontSize: size });
        css(text({ tone: 'red' }));
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red
    fontSize: ~
    ");
}

#[test]
fn plain_and_destructured_params_mix() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const tone = (base: string, { shade = '500' }: { shade?: string } = {}) => `${base}.${shade}`;
        css({ color: tone('red'), bg: tone('blue', { shade: '700' }) });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color: red.500
    bg: blue.700
    ");
}

#[test]
fn destructured_rest_param_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const text = ({ tone, ...rest }: { tone: string }) => ({ color: tone, ...rest });
        css({ ...text({ tone: 'red' }), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn computed_key_destructured_param_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const key = 'tone';
        const text = ({ [key]: color }: Record<string, string>) => ({ color });
        css({ ...text({ tone: 'red' }), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn array_destructured_param_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const text = ([color]: string[]) => ({ color });
        css({ ...text(['red']), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn destructuring_null_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const text = ({ tone }: { tone: string }) => ({ color: tone });
        css({ ...text(null as any), margin: '8px' });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"margin: 8px");
}

#[test]
fn multi_statement_body_helper_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function f() {
          const x = 'red';
          return x;
        }
        css({ color: f() });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"color: red");
}

#[test]
fn mutated_pure_helper_binding_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        let f = () => 'red';
        f = () => 'blue';
        css({ color: f() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn function_expression_iife_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        css({ color: (function () { return 'red'; })() });
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_eq!(json["color"], "red");
}

#[test]
fn class_static_method_reference_does_not_fold() {
    // Class members are never evaluated.
    let src = indoc! {r"
        import { css } from '@panda/css';
        class Colors {
          static primary() {
            return 'red';
          }
        }
        const primary = Colors.primary;
        css({ color: primary() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn generator_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function* pickColor() {
          yield 'red';
        }
        css({ color: pickColor() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn for_loop_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function sumUp() {
          let total = 0;
          for (let i = 0; i < 3; i++) {
            total += i;
          }
          return total;
        }
        css({ opacity: sumUp() });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn while_loop_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function firstPositive(xs: number[]) {
          let i = 0;
          while (xs[i] <= 0) {
            i++;
          }
          return xs[i];
        }
        css({ opacity: firstPositive([-1, -1, 2]) });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn array_map_method_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const shout = (xs: string[]) => xs.map((x) => x.toUpperCase())[0];
        css({ color: shout(['red']) });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn array_reduce_method_helper_does_not_fold() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);
        css({ opacity: sum([1, 2, 3]) });
    "};
    assert!(run(src).calls.is_empty());
}

#[test]
fn pure_helper_folds_inside_cva_base() {
    // Pure-fn folding isn't `css()`-specific: `cva`/`sva`/JSX style props all
    // route through the same `expression_to_literal`, so a helper call
    // inside a `cva` slot resolves exactly like it would in `css()`.
    let src = indoc! {r"
        import { cva } from '@panda/css';
        const tone = (shade: string) => `red.${shade}`;
        const button = cva({
          base: { color: tone('600') },
        });
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_eq!(json["base"]["color"], "red.600");
}

#[test]
fn pure_helper_folds_inside_jsx_style_prop() {
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        const tone = (shade: string) => `red.${shade}`;
        const el = <Box color={tone('600')} />;
    "};
    let json = serde_json::to_value(&run_jsx(src).jsx[0].data).unwrap();
    assert_eq!(json["color"], "red.600");
}

#[test]
fn conditional_with_identifier_test_folds() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const dark = true;
        css({ color: dark ? 'white' : 'black' });
    "};
    assert_yaml_snapshot!(run(src).calls, @"
    - category: css
      name: css
      alias: css
      data:
        - color: white
      span:
        start: 53
        end: 93
    ");
}

// --- nested-scope semantics ---

#[test]
fn inner_scope_shadows_outer_same_named_const() {
    // Two `const color` bindings — module-level and function-local —
    // with the JSX inside the function. The local binding wins via
    // oxc_semantic's symbol resolution.
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        const color = 'never.500';
        function Wrapper() {
          const color = 'orange.500';
          return <Box color={color} />;
        }
    "};
    let json = serde_json::to_value(&run_jsx(src).jsx[0].data).unwrap();
    assert_eq!(
        json["color"], "orange.500",
        "inner scope's binding should win, not the module-level one",
    );
}

#[test]
fn closure_captures_outer_const() {
    // No inner shadow — the function-local const points at the
    // module-level binding, which the resolver follows transitively.
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        const referenced = 'orange.600';
        function Wrapper() {
          const color = referenced;
          return <Box color={color} />;
        }
    "};
    let json = serde_json::to_value(&run_jsx(src).jsx[0].data).unwrap();
    assert_eq!(json["color"], "orange.600");
}

// --- unfoldable bindings ---

#[test]
fn function_used_as_a_value_drops() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const getColor = () => 'red';
        css({ color: getColor });
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "function-valued binding should not fold: {calls:#?}"
    );
}

#[test]
fn identifier_without_initializer_drops() {
    // `let color;` — declared but uninitialized. Reading it at runtime
    // yields `undefined`; we drop rather than emit a phantom value.
    let src = indoc! {r"
        import { css } from '@panda/css';
        let color;
        css({ color });
    "};
    let calls = run(src).calls;
    assert!(
        calls.is_empty(),
        "uninitialized binding should not fold: {calls:#?}"
    );
}

#[test]
fn chained_element_access_on_resolved_object() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        const colors = { red: { 500: '#ef4444' } };
        css({ color: colors['red']['500'] });
    "};
    let json = serde_json::to_value(&run(src).calls[0].data[0]).unwrap();
    assert_eq!(json["color"], "#ef4444");
}

fn assert_no_helper_warning(usage: &ExtractUsage) {
    assert!(
        usage
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code != "pure_helper_unevaluated"),
        "{:?}",
        usage.diagnostics
    );
}

#[test]
fn unevaluated_helper_with_static_args_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        css({ ...card('red'), margin: '8px' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_with_dynamic_args_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        export const make = (tone: string) => css({ ...card(tone), margin: '8px' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn evaluated_helper_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          const rule = { color: tone };
          return rule;
        }
        css({ ...card('red'), margin: '8px' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn builtin_and_dynamic_token_calls_do_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        import { token } from '@panda/tokens';
        export const make = (path: string) =>
          css({ color: token(path), ...Object.fromEntries([['margin', '8px']]) });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_picking_a_ternary_branch_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        export function Panel() {
          const expanded = useExpanded();
          return css(expanded ? { color: 'red' } : { color: 'blue' });
        }
    "};
    let usage = run(src);
    assert_no_helper_warning(&usage);
    assert_yaml_snapshot!(usage.calls[0].data[0], @"
    kind: conditional
    branches:
      - color: red
      - color: blue
    ");
}

#[test]
fn hook_result_guarding_a_style_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        export const panel = () => css(useExpanded() && { color: 'red' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_in_a_comparison_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        export const panel = () => css(useExpanded() === true ? { color: 'red' } : { color: 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_as_a_lookup_key_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        const tones = { true: { color: 'red' }, false: { color: 'blue' } };
        export const panel = () => css(tones[String(useExpanded())]);
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_passed_to_css_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        css(card('red'));
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_held_in_a_const_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        const styles = card('red');
        css(styles);
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_as_a_property_value_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function tone(name: string) {
          if (name === 'danger') return 'red';
          return 'blue';
        }
        css({ color: tone('danger') });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_picking_a_property_value_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        export const panel = () => css({ color: useExpanded() ? 'red' : 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_picking_a_spread_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        export const panel = () => css({ ...(useExpanded() ? { color: 'red' } : {}), margin: '8px' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_with_static_args_picking_a_branch_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function useBreakpoint(name: string) {
          if (typeof window === 'undefined') return false;
          return window.matchMedia(name).matches;
        }
        export const panel = () => css(useBreakpoint('md') ? { color: 'red' } : { color: 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_picking_a_jsx_style_prop_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        import { Box } from '@panda/jsx';
        export const Panel = () => <Box color={useExpanded() ? 'red' : 'blue'} />;
    "};
    assert_no_helper_warning(&run_jsx(src));
}

#[test]
fn unevaluated_helper_in_a_ternary_branch_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        export const panel = (flag: boolean) => css(flag ? card('red') : { color: 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_as_a_second_css_argument_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        css({ margin: '8px' }, card('red'));
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_in_a_jsx_style_prop_does_not_warn() {
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        function tone(name: string) {
          if (name === 'danger') return 'red';
          return 'blue';
        }
        export const Alert = () => <Box color={tone('danger')} />;
    "};
    assert_no_helper_warning(&run_jsx(src));
}

#[test]
fn unevaluated_helper_calls_do_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        css(card('red'));
        css({ ...card('blue') });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn optional_call_to_unevaluated_helper_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        css(card?.('red'));
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_left_of_nullish_keeps_fallback_without_warning() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function card(tone: string) {
          if (!tone) return {};
          return { color: tone };
        }
        css(card('red') ?? { color: 'blue' });
    "};
    let usage = run(src);
    assert_no_helper_warning(&usage);
    assert_yaml_snapshot!(usage.calls[0].data[0], @"color: blue");
}

#[test]
fn unevaluated_helper_in_a_template_value_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        css({ width: `${size(2)}px`, color: 'red' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_in_arithmetic_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        css({ width: size(2) * 4 });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_in_string_concatenation_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        css({ width: size(2) + 'px' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn negated_unevaluated_helper_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        css({ marginTop: -size(2) });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_picking_a_template_part_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        export const panel = () => css({ width: `${useExpanded() ? 8 : 4}px` });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn binding_used_as_a_test_then_as_a_value_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const width = size(2);
        css(width ? { color: 'red' } : { color: 'blue' });
        css({ width: `${width}px` });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn partial_object_read_as_a_test_then_as_a_value_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const values = { width: size(2), label: 'card' };
        css(values ? { color: 'red' } : { color: 'blue' });
        css({ width: `${values.width}px`, color: 'green' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn partial_object_read_as_a_value_then_as_a_test_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const values = { width: size(2), label: 'card' };
        css({ width: `${values.width}px`, color: 'green' });
        css(values ? { color: 'red' } : { color: 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn array_read_as_a_test_then_as_a_value_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const sizes = [size(2), 8];
        css(sizes ? { color: 'red' } : { color: 'blue' });
        css({ width: `${sizes[0]}px` });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn array_read_as_a_value_then_as_a_test_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const sizes = [size(2), 8];
        css({ width: `${sizes[0]}px` });
        css(sizes ? { color: 'red' } : { color: 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn nested_binding_read_as_a_test_then_as_a_value_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const width = size(2);
        const values = { width, label: 'card' };
        css(values ? { color: 'red' } : { color: 'blue' });
        css({ width: values.width });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn nested_binding_read_as_a_value_then_as_a_test_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const width = size(2);
        const values = { width, label: 'card' };
        css({ width: values.width });
        css(values ? { color: 'red' } : { color: 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn helper_reading_an_outer_object_read_as_a_test_then_as_a_value_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const values = { width: size(2), label: 'card' };
        const pickWidth = () => values.width;
        css(pickWidth() ? { color: 'red' } : { color: 'blue' });
        css({ width: pickWidth() });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn helper_reading_an_outer_object_read_as_a_value_then_as_a_test_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const values = { width: size(2), label: 'card' };
        const pickWidth = () => values.width;
        css({ width: pickWidth() });
        css(pickWidth() ? { color: 'red' } : { color: 'blue' });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_as_a_direct_lookup_key_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        const tones = { true: { color: 'red' }, false: { color: 'blue' } };
        export const panel = () => css(tones[useExpanded()]);
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn hook_result_as_an_optional_lookup_key_does_not_warn() {
    let src = indoc! {r"
        import { createContext, useContext } from 'react';
        import { css } from '@panda/css';
        const ExpandedContext = createContext(false);
        const useExpanded = () => useContext(ExpandedContext);
        const tones = { true: { color: 'red' }, false: { color: 'blue' } };
        export const panel = () => css(tones?.[useExpanded()]);
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_as_a_lookup_key_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const widths = { 8: { width: '8px' } };
        css(widths[size(2)]);
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unevaluated_helper_as_a_computed_style_key_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function selector(name: string) {
          if (!name) return '&';
          return `&[data-${name}]`;
        }
        css({ [selector('open')]: { color: 'red' } });
    "};
    assert_no_helper_warning(&run(src));
}

#[test]
fn unsupported_helper_style_values_keep_static_siblings_without_warning() {
    for width in [
        "size(2)",
        "`${size(2)}px`",
        "size(2) + 'px'",
        "size(2) * 4",
        "-size(2)",
    ] {
        let source = format!(
            "import {{ css }} from '@panda/css'; function size(n: number) {{ if (n < 0) return 0; return n * 4; }} css({{ width: {width}, color: 'red' }});"
        );
        let usage = run(&source);
        assert!(
            usage.diagnostics.is_empty(),
            "{width}: {:?}",
            usage.diagnostics
        );
        assert_eq!(
            serde_json::to_value(&usage.calls[0].data[0]).unwrap(),
            serde_json::json!({ "color": "red" }),
            "{width}"
        );
    }
}

#[test]
fn unsupported_helper_in_an_unselected_property_does_not_warn() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        function size(n: number) {
          if (n < 0) return 0;
          return n * 4;
        }
        const values = { width: size(2), color: 'red' };
        css({ color: values.color });
    "};
    let usage = run(src);
    assert!(usage.diagnostics.is_empty());
    assert_yaml_snapshot!(usage.calls[0].data[0], @"color: red");
}

#[test]
fn component_destructured_prop_default_is_extracted() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        export function Button({ tone, size = 'xs' }: { tone: string; size?: string }) {
          return css({ color: tone, fontSize: size });
        }
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"fontSize: xs");
}

#[test]
fn component_plain_param_default_is_extracted() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        export const text = (size = 'md') => css({ fontSize: size });
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"fontSize: md");
}

#[test]
fn component_nested_and_object_defaults_are_extracted() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        export function Card({ space: { x = '4' } = {}, size = 'xl' }: { space?: { x?: string }; size?: string } = {}) {
          return css({ paddingInline: x, fontSize: size });
        }
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @r#"
    paddingInline: "4"
    fontSize: xl
    "#);
}

#[test]
fn component_destructured_local_default_is_extracted() {
    let src = indoc! {r"
        import { css } from '@panda/css';
        export function Card(props: { size?: string }) {
          const { size = 'lg' } = props;
          return css({ fontSize: size });
        }
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"fontSize: lg");
}

#[test]
fn component_prop_default_in_a_style_prop_is_extracted() {
    let src = indoc! {r"
        import { Box } from '@panda/jsx';
        export const Tag = ({ size = 'sm' }: { size?: string }) => <Box fontSize={size} />;
    "};
    assert_yaml_snapshot!(run_jsx(src).jsx[0].data, @"fontSize: sm");
}

#[test]
fn prop_default_is_not_a_known_value_in_a_ternary() {
    // The caller can pass another `size`, so both branches stay.
    let src = indoc! {r"
        import { css } from '@panda/css';
        export function Button({ size = 'xs' }: { size?: string }) {
          return css({ color: size === 'xs' ? 'red' : 'blue' });
        }
    "};
    assert_yaml_snapshot!(run(src).calls[0].data[0], @"
    color:
      kind: conditional
      branches:
        - red
        - blue
    ");
}
