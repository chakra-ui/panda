use std::fmt::Write as _;

use indoc::indoc;
use insta::assert_snapshot;
use pandacss_extractor::{ExtractVerboseResult, extract_verbose};

use crate::common::{panda_config, panda_jsx_config};

fn blocks(source: &str, result: &ExtractVerboseResult) -> String {
    let text = |span: pandacss_extractor::Span| &source[span.start as usize..span.end as usize];
    let mut out = String::new();

    for block in &result.style_blocks {
        let members: Vec<_> = block
            .members
            .iter()
            .map(|member| match &member.name {
                Some(name) => name.clone(),
                None => format!("<{}>", text(member.span)),
            })
            .collect();

        writeln!(
            out,
            "{:?}#{} [{}] {} | inner=`{}`",
            block.owner.kind,
            block.owner.index,
            block.path.join("."),
            members.join(", "),
            text(block.inner),
        )
        .unwrap();
    }

    out
}

#[test]
fn css_call_lists_every_member_with_spreads_and_computed_keys_as_barriers() {
    let source = indoc! {"
        import { css } from '@panda/css'
        css({ color: 'red', ...base, [key]: 1, _hover: { bg: 'blue' } })
    "};
    let result = extract_verbose(source, "app.tsx", &panda_config());

    assert_snapshot!(blocks(source, &result), @"
    Call#0 [] color, <...base>, <[key]: 1>, _hover | inner=` color: 'red', ...base, [key]: 1, _hover: { bg: 'blue' } `
    Call#0 [_hover] bg | inner=` bg: 'blue' `
    ");
}

#[test]
fn every_style_argument_of_a_call_is_its_own_block() {
    let source = indoc! {"
        import { css } from '@panda/css'
        css({ color: 'red' }, { margin: '4' })
    "};
    let result = extract_verbose(source, "app.tsx", &panda_config());

    assert_snapshot!(blocks(source, &result), @"
    Call#0 [] color | inner=` color: 'red' `
    Call#0 [] margin | inner=` margin: '4' `
    ");
}

#[test]
fn recipe_base_and_variants_are_nested_blocks() {
    let source = indoc! {"
        import { cva } from '@panda/css'
        cva({ base: { color: 'red' }, variants: { size: { sm: { p: '2' } } } })
    "};
    let result = extract_verbose(source, "app.tsx", &panda_config());

    assert_snapshot!(blocks(source, &result), @"
    Call#0 [] base, variants | inner=` base: { color: 'red' }, variants: { size: { sm: { p: '2' } } } `
    Call#0 [base] color | inner=` color: 'red' `
    Call#0 [variants] size | inner=` size: { sm: { p: '2' } } `
    Call#0 [variants.size] sm | inner=` sm: { p: '2' } `
    Call#0 [variants.size.sm] p | inner=` p: '2' `
    ");
}

#[test]
fn jsx_tag_lists_its_attributes_and_css_prop_object() {
    let source = indoc! {r#"
        import { Box } from '@panda/jsx'
        const A = () => <Box color="red" {...rest} onClick={go} css={{ margin: '4' }} />
    "#};
    let result = extract_verbose(source, "app.tsx", &panda_jsx_config());

    assert_snapshot!(blocks(source, &result), @r#"
    Jsx#0 [] color, <{...rest}>, onClick, css | inner=` color="red" {...rest} onClick={go} css={{ margin: '4' }} /`
    Jsx#0 [css] margin | inner=` margin: '4' `
    "#);
}
