mod common;

use common::create_config;
use indoc::indoc;
use insta::assert_snapshot;
use serde_json::json;

use pandacss_system::System;

fn order_warnings(source: &str) -> String {
    let config = create_config(json!({
        "jsxFramework": "react",
        "utilities": {
            "color": { "className": "c" },
            "background": { "className": "bg", "shorthand": "bg" }
        },
        "conditions": {
            "hover": "&:is(:hover, [data-hover])",
            "active": "&:is(:active, [data-active])",
            "before": "&::before",
            "marker": "&::marker, &::-webkit-details-marker",
            "placeholder": "&::placeholder, &[data-placeholder]",
            "after": "&::after",
            "scrollbarTrack": "&::-webkit-scrollbar-track",
            "scrollbarThumb": "&::-webkit-scrollbar-thumb"
        },
        "theme": { "breakpoints": { "md": "768px", "lg": "1024px" } }
    }));
    let system = System::new(config.clone()).expect("valid config");
    let result = pandacss_compiler::inspect_file_source(&system, &config, "app.tsx", source);
    result
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "condition_order_by_text")
        .map(|diagnostic| {
            let span = diagnostic.span.expect("span");
            format!(
                "{}\n  at: {}\n  help: {}",
                diagnostic.message,
                &source[span.start as usize..span.end as usize],
                diagnostic.help.as_deref().unwrap_or_default().join(" ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn warns_when_a_later_has_condition_sorts_before_an_earlier_one() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&:has(> input[aria-invalid=true])': { color: 'red' },
          '&:has(> input:checked)': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&:has(> input:checked)` doesn't override `&:has(> input[aria-invalid=true])` for `color`. Both have the same specificity, so Panda orders them by selector text and `&:has(> input[aria-invalid=true])` comes last.
      at: color: 'blue'
      help: To make `&:has(> input:checked)` win where both match, nest it inside `&:has(> input[aria-invalid=true])`.
    ");
}

#[test]
fn stays_quiet_when_selector_text_matches_the_written_order() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&:has(> input:checked)': { color: 'blue' },
          '&:has(> input[aria-invalid=true])': { color: 'red' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_when_specificity_decides_the_winner() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&:has(> input:checked)': { color: 'blue' },
          '&:has(> .error)': { color: 'red' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_when_state_rank_decides_the_winner() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          _active: { color: 'black' },
          _hover: { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_for_different_properties() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]': { color: 'red' },
          '&[data-a]': { bg: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_when_the_condition_is_nested() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]': {
            color: 'red',
            '&[data-a]': { color: 'blue' },
          },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_across_separate_style_objects() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({ '&[data-z]': { color: 'red' } })
        css({ '&[data-a]': { color: 'blue' } })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_for_the_same_property_written_as_a_shorthand() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]': { background: 'red' },
          '&[data-a]': { bg: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]` doesn't override `&[data-z]` for `background`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]` comes last.
      at: bg: 'blue'
      help: To make `&[data-a]` win where both match, nest it inside `&[data-z]`.
    ");
}

#[test]
fn warns_for_conditions_on_the_value() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          color: { '&[data-z]': 'red', '&[data-a]': 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]` doesn't override `&[data-z]` for `color`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]` comes last.
      at: color: { '&[data-z]': 'red', '&[data-a]': 'blue' }
      help: To make `&[data-a]` win where both match, nest it inside `&[data-z]`.
    ");
}

#[test]
fn warns_inside_the_same_breakpoint_only() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          md: { '&[data-z]': { color: 'red' }, '&[data-a]': { color: 'blue' } },
          lg: { '&[data-y]': { color: 'red' } },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `md &[data-a]` doesn't override `md &[data-z]` for `color`. Both have the same specificity, so Panda orders them by selector text and `md &[data-z]` comes last.
      at: color: 'blue'
      help: To make `md &[data-a]` win where both match, nest it inside `md &[data-z]`.
    ");
}

#[test]
fn warns_for_jsx_style_props() {
    let source = indoc! {r"
        import { styled } from '@panda/jsx'
        const a = <styled.div css={{ '&[data-z]': { color: 'red' }, '&[data-a]': { color: 'blue' } }} />
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]` doesn't override `&[data-z]` for `color`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]` comes last.
      at: color: 'blue'
      help: To make `&[data-a]` win where both match, nest it inside `&[data-z]`.
    ");
}

#[test]
fn stays_quiet_for_a_base_value_and_one_condition() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({ color: { base: 'red', '&[data-a]': 'blue' } })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_across_cva_variant_options() {
    let source = indoc! {r"
        import { cva } from '@panda/css'
        cva({
          variants: {
            size: {
              sm: { '&[data-z]': { color: 'red' } },
              lg: { '&[data-a]': { color: 'blue' } },
            },
          },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_across_sva_slots() {
    let source = indoc! {r"
        import { sva } from '@panda/css'
        sva({
          slots: ['root', 'label'],
          base: {
            root: { '&[data-z]': { color: 'red' } },
            label: { '&[data-a]': { color: 'blue' } },
          },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_inside_one_sva_slot() {
    let source = indoc! {r"
        import { sva } from '@panda/css'
        sva({
          slots: ['root'],
          base: {
            root: { '&[data-z]': { color: 'red' }, '&[data-a]': { color: 'blue' } },
          },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]` doesn't override `&[data-z]` for `color`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]` comes last.
      at: color: 'blue'
      help: To make `&[data-a]` win where both match, nest it inside `&[data-z]`.
    ");
}

#[test]
fn stays_quiet_when_the_later_value_is_important() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({ '&[data-z]': { color: 'red' }, '&[data-a]': { color: 'blue !important' } })
        css({ '&[data-z]': { color: 'red' }, '&[data-a]': { color: 'blue!' } })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_when_both_values_are_important() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({ '&[data-z]': { color: 'red !important' }, '&[data-a]': { color: 'blue !important' } })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]` doesn't override `&[data-z]` for `color`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]` comes last.
      at: color: 'blue !important'
      help: To make `&[data-a]` win where both match, nest it inside `&[data-z]`.
    ");
}

#[test]
fn stays_quiet_for_conditions_on_different_pseudo_elements() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          _scrollbarTrack: { background: 'red' },
          _scrollbarThumb: { background: 'blue' },
          '&:has(> input:checked)::before': { color: 'red' },
          '&:has(> input[aria-invalid=true])::after': { color: 'blue' },
          '&:has(> input[aria-invalid=true])::-webkit-scrollbar-track:hover': { background: 'blue' },
          '&:has(> input:checked)::-webkit-scrollbar-thumb:hover': { background: 'red' },
          '&:has(> input:checked):before': { color: 'red' },
          '&:has(> input[aria-invalid=true]):after': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_for_conditions_on_the_same_pseudo_element() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&:has(> input[aria-invalid=true])::before': { color: 'red' },
          '&:has(> input:checked)::before': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&:has(> input:checked)::before` doesn't override `&:has(> input[aria-invalid=true])::before` for `color`. Both have the same specificity, so Panda orders them by selector text and `&:has(> input[aria-invalid=true])::before` comes last.
      at: color: 'blue'
      help: To make `&:has(> input:checked)::before` win where both match, nest `&:has(> input:checked)` inside `&:has(> input[aria-invalid=true])::before`.
    ");
}

#[test]
fn warns_when_pseudo_elements_may_overlap() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&:has(> input[aria-invalid=true])::BEFORE': { color: 'red' },
          '&:has(> input:checked)::before': { color: 'blue' },
        })
        css({
          '&:has(> input[aria-invalid=true])::part(a)': { color: 'red' },
          '&:has(> input:checked)::part(b)': { color: 'blue' },
        })
    "};
    assert_eq!(
        order_warnings(source).matches("doesn't override").count(),
        2
    );
}

#[test]
fn stays_quiet_for_before_and_after() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          _before: { content: '\'\'', color: 'red' },
          _after: { content: '\'\'', color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_for_a_pseudo_element_and_a_state() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({ _before: { color: 'red' }, _hover: { color: 'blue' } })
        css({ _hover: { color: 'red' }, _before: { color: 'blue' } })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn stays_quiet_for_selector_lists_on_different_pseudo_elements() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({ _before: { color: 'red' }, _marker: { color: 'blue' } })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_when_a_selector_list_shares_a_pseudo_element() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::marker': { color: 'red' },
          '&[data-a]::marker, &[data-a]::after': { color: 'blue' },
        })
    "};
    assert_eq!(
        order_warnings(source).matches("doesn't override").count(),
        1
    );
}

#[test]
fn warns_for_a_vendor_alias_of_the_same_pseudo_element() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::-webkit-input-placeholder': { color: 'red' },
          '&[data-a]::placeholder': { color: 'blue' },
        })
    "};
    assert_eq!(
        order_warnings(source).matches("doesn't override").count(),
        1
    );
}

#[test]
fn ignores_pseudo_elements_inside_functional_pseudo_classes() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&:is(:hover, [data-z])::before': { color: 'red' },
          '&:where(.a, .b):has(> input:checked)::after': { color: 'blue' },
          '&:not([data-a], [data-b])::-webkit-scrollbar-thumb': { color: 'green' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_for_the_same_pseudo_element_after_functional_pseudo_classes() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&:is(.z, [data-z])::before': { color: 'red' },
          '&:is(.a, [data-a])::before': { color: 'blue' },
        })
    "};
    assert_eq!(
        order_warnings(source).matches("doesn't override").count(),
        1
    );
}

#[test]
fn stays_quiet_for_a_chained_pseudo_element() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::marker': { color: 'red' },
          '&[data-a]::before::marker': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_for_the_legacy_and_modern_form_of_one_pseudo_element() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::before': { color: 'red' },
          '&[data-a]:before': { color: 'blue' },
        })
    "};
    assert_eq!(
        order_warnings(source).matches("doesn't override").count(),
        1
    );
}

#[test]
fn stays_quiet_when_list_items_that_style_one_box_differ_in_specificity() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::before, &#x::after': { color: 'red' },
          '&[data-a][data-b]::before, &#y::marker': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"");
}

#[test]
fn warns_when_list_items_that_style_one_box_tie() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::before, &#x::after': { color: 'red' },
          '&[data-a]::before, &#y::marker': { color: 'blue' },
        })
    "};
    assert_eq!(
        order_warnings(source).matches("doesn't override").count(),
        1
    );
}

#[test]
fn warns_when_a_list_ties_on_one_box_despite_a_stronger_item_elsewhere() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::before, &#x::after': { color: 'red' },
          '&[data-a]::before': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]::before` doesn't override `&[data-z]::before, &#x::after` for `color`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]::before, &#x::after` comes last.
      at: color: 'blue'
      help: To make `&[data-a]::before` win where both match, nest `&[data-a]` inside `&[data-z]::before`.
    ");
}

#[test]
fn help_nests_inside_a_named_list_condition_item_only() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({ _marker: { color: 'red' }, '&::marker': { color: 'blue' } })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&::marker` doesn't override `_marker` for `color`. Both have the same specificity, so Panda orders them by selector text and `_marker` comes last.
      at: color: 'blue'
      help: To make `&::marker` win where both match, give it a higher specificity than the `&::marker` in `_marker`.
    ");
}

#[test]
fn help_falls_back_when_a_state_follows_the_pseudo_element() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::-webkit-scrollbar-thumb:horizontal': { color: 'red' },
          '&[data-a]::-webkit-scrollbar-thumb:vertical': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]::-webkit-scrollbar-thumb:vertical` doesn't override `&[data-z]::-webkit-scrollbar-thumb:horizontal` for `color`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]::-webkit-scrollbar-thumb:horizontal` comes last.
      at: color: 'blue'
      help: To make `&[data-a]::-webkit-scrollbar-thumb:vertical` win where both match, give it a higher specificity than `&[data-z]::-webkit-scrollbar-thumb:horizontal`.
    ");
}

#[test]
fn help_falls_back_for_a_functional_pseudo_element() {
    let source = indoc! {r"
        import { css } from '@panda/css'
        css({
          '&[data-z]::part(a)': { color: 'red' },
          '&[data-a]::part(b)': { color: 'blue' },
        })
    "};
    assert_snapshot!(order_warnings(source), @"
    `&[data-a]::part(b)` doesn't override `&[data-z]::part(a)` for `color`. Both have the same specificity, so Panda orders them by selector text and `&[data-z]::part(a)` comes last.
      at: color: 'blue'
      help: To make `&[data-a]::part(b)` win where both match, give it a higher specificity than `&[data-z]::part(a)`.
    ");
}
