//! Project state across read failures, hydration, and clears, plus utility
//! transforms.

use crate::common::{create_config, create_project};
use indoc::indoc;
use pandacss_encoder::AtomValue;
use pandacss_literal::Literal;
use pandacss_project::{BuildInfo, Project};
use pandacss_system::ParseTransforms;
use serde_json::json;

#[test]
fn rereading_an_unchanged_file_clears_a_previous_read_failure() {
    let mut project = create_project(json!({}));
    let source = "import { css } from '@panda/css'; css({ color: 'red' })";
    project.parse_file("file.ts", source);
    let atoms = project.atoms().clone();
    project.record_read_failure(
        "file.ts",
        &std::io::Error::from(std::io::ErrorKind::NotFound),
    );
    assert!(!project.file_diagnostics().is_empty());
    assert!(project.parse_file("file.ts", source).diagnostics.is_empty());
    assert!(project.file_diagnostics().is_empty());
    assert!(
        project
            .get_file("file.ts")
            .unwrap()
            .diagnostics()
            .is_empty()
    );
    assert_eq!(project.atoms(), &atoms);
}

/// Build info with a `button` recipe plus a view transition, position-try and keyframes.
fn library_build_info() -> BuildInfo {
    let mut library = create_project(json!({
        "theme": { "recipes": { "button": { "base": { "color": "red" } } } }
    }));
    library.parse_file(
        "button.ts",
        "import { button } from '@panda/recipes'; button({})",
    );
    library.parse_file(
        "special.ts",
        indoc! {r"
            import { viewTransition, positionTry, keyframes } from '@panda/css';
            viewTransition({ old: { opacity: 0 } });
            positionTry({ top: 'anchor(bottom)' });
            keyframes({ to: { opacity: 0 } });
        "},
    );
    library.build_info("^2".into())
}

fn factory_names(source: &str) -> Vec<String> {
    let mut project = create_project(json!({}));
    project.parse_file(
        "app.ts",
        &format!(
            "import {{ css, keyframes, positionTry, viewTransition }} from '@panda/css'; {source}"
        ),
    );
    let config = create_config(json!({}));
    let snapshots = project.stylesheet_snapshots(&config);
    let keyframes = snapshots.inline_keyframes.iter().map(|item| &item.name);
    let position_try = snapshots.position_try.iter().map(|item| &item.ident);
    let view_transitions = snapshots
        .view_transitions
        .iter()
        .map(|item| &item.class_name);
    let mut names: Vec<_> = keyframes
        .chain(position_try)
        .chain(view_transitions)
        .cloned()
        .collect();
    names.sort();
    names
}

#[test]
fn a_factory_with_a_condition_emits_every_version_it_can_return() {
    for (conditional, versions) in [
        (
            "keyframes({ to: { opacity: a ? 0 : 1 } })",
            "keyframes({ to: { opacity: 0 } }); keyframes({ to: { opacity: 1 } })",
        ),
        (
            "keyframes(a ? { to: { opacity: 0 } } : { to: { opacity: 1 } })",
            "keyframes({ to: { opacity: 0 } }); keyframes({ to: { opacity: 1 } })",
        ),
        (
            "keyframes({ from: { top: 0 }, ...(a && { to: { top: 1 } }) })",
            "keyframes({ from: { top: 0 } }); keyframes({ from: { top: 0 }, to: { top: 1 } })",
        ),
        (
            "keyframes({ to: { top: 1, left: a && 2 } })",
            "keyframes({ to: { top: 1, left: 2 } }); keyframes({ to: { top: 1, left: false } }); keyframes({ to: { top: 1, left: null } })",
        ),
        (
            "keyframes({ to: { ...(a && { top: 1 }), top: 0 } })",
            "keyframes({ to: { top: 0 } })",
        ),
        (
            "keyframes({ to: { ...(a || { top: 1 }), top: 0 } })",
            "keyframes({ to: { top: 0 } })",
        ),
        (
            "keyframes({ to: { opacity: a ? 1 : unknown } })",
            "keyframes({ to: { opacity: 1 } })",
        ),
        (
            "positionTry({ top: '1px', ...(a && { left: '1px' }) })",
            "positionTry({ top: '1px' }); positionTry({ top: '1px', left: '1px' })",
        ),
        (
            "viewTransition({ old: { opacity: a ? 0 : 1 } })",
            "viewTransition({ old: { opacity: 0 } }); viewTransition({ old: { opacity: 1 } })",
        ),
        (
            "css({ animationName: keyframes({ to: { opacity: a ? 0 : 1 } }) })",
            "keyframes({ to: { opacity: 0 } }); keyframes({ to: { opacity: 1 } })",
        ),
    ] {
        assert_eq!(
            factory_names(conditional),
            factory_names(versions),
            "{conditional}"
        );
    }
}

#[test]
fn a_factory_with_a_comparison_has_no_null_version() {
    for call in [
        "keyframes({ to: { top: 1, left: size === 'sm' && 2 } })",
        "keyframes({ to: { top: 1, left: !a && 2 } })",
        "keyframes({ to: { top: 1, left: count > 2 && 2 } })",
    ] {
        assert_eq!(factory_names(call).len(), 2, "{call}");
    }
}

#[test]
fn a_factory_with_only_unknown_values_emits_nothing() {
    for call in [
        "keyframes({ ...frames })",
        "keyframes({ to: { opacity: props.x } })",
        "keyframes({ to: { opacity: a ? props.x : props.y } })",
        "positionTry({ top: props.x })",
        "viewTransition({ old: { opacity: props.x } })",
        "css({ animationName: keyframes({ to: { opacity: props.x } }) })",
    ] {
        assert_eq!(factory_names(call), Vec::<String>::new(), "{call}");
    }
}

#[test]
fn a_factory_with_too_many_versions_keeps_the_first_ones() {
    let call = "keyframes({ from: { top: a ? 1 : 0, left: b ? 1 : 0, right: c ? 1 : 0, bottom: d ? 1 : 0 }, to: { top: e ? 1 : 0, left: f ? 1 : 0, right: g ? 1 : 0 } })";

    assert_eq!(factory_names(call).len(), 64);
}

#[test]
fn a_condition_used_twice_in_a_factory_has_one_answer() {
    let both = "keyframes({ from: { top: 0 }, to: { top: 1 } }); keyframes({ from: { top: 1 }, to: { top: 0 } })";
    for source in [
        "keyframes({ from: { top: open ? 0 : 1 }, to: { top: open ? 1 : 0 } })",
        "keyframes({ from: { top: open ? 0 : 1 }, to: { top: !open ? 0 : 1 } })",
        "keyframes({ from: { top: s === 'a' ? 0 : 1 }, to: { top: s === 'a' ? 1 : 0 } })",
    ] {
        assert_eq!(factory_names(source), factory_names(both), "{source}");
    }
    for source in [
        "keyframes({ from: { top: a ? 0 : 1 }, to: { top: b ? 1 : 0 } })",
        "keyframes({ from: { top: next() ? 0 : 1 }, to: { top: next() ? 1 : 0 } })",
        "keyframes({ from: { top: !a && b ? 0 : 1 }, to: { top: a && b ? 1 : 0 } })",
    ] {
        assert_eq!(factory_names(source).len(), 4, "{source}");
    }
}

#[test]
fn css_with_conditional_keyframes_gets_a_class_for_each_name() {
    let mut project = create_project(json!({}));
    project.parse_file(
        "app.ts",
        "import { css, keyframes } from '@panda/css'; css({ animationName: keyframes({ to: { opacity: a ? 0 : 1 } }) });",
    );

    assert_eq!(project.atoms().len(), 2);
}

#[test]
fn clear_removes_hydrated_recipes() {
    let info = library_build_info();
    assert!(!info.recipes.base.is_empty());
    let mut project = create_project(json!({}));
    assert!(project.hydrate("library", &info, None));
    project.clear();
    assert!(project.is_empty());
    assert!(
        project
            .stylesheet_snapshots(&create_config(json!({})))
            .encoded_recipes
            .base
            .is_empty()
    );
}

/// Hydrates the library, then re-hydrates a corrupted copy: the corrupt copy
/// must be rejected without touching the good state, and rejected on a fresh
/// project too.
fn assert_corrupt_hydration_keeps_last_good_state(corrupt: impl FnOnce(&mut BuildInfo)) {
    let info = library_build_info();
    let mut project = create_project(json!({}));
    assert!(project.hydrate("library", &info, None));
    let before = serde_json::to_value(project.build_info("^2".into())).unwrap();

    let mut corrupted = info.clone();
    corrupted.recipes.base.clear();
    corrupt(&mut corrupted);

    assert!(!project.hydrate("library", &corrupted, None));
    assert_eq!(
        serde_json::to_value(project.build_info("^2".into())).unwrap(),
        before
    );
    let mut fresh = create_project(json!({}));
    assert!(!fresh.hydrate("library", &corrupted, None));
    assert!(fresh.is_empty());
}

#[test]
fn a_corrupt_view_transition_is_rejected_and_keeps_the_last_good_state() {
    assert_corrupt_hydration_keeps_last_good_state(|info| {
        info.view_transitions[0].cls = u32::MAX;
    });
}

#[test]
fn a_corrupt_position_try_is_rejected_and_keeps_the_last_good_state() {
    assert_corrupt_hydration_keeps_last_good_state(|info| {
        info.position_try[0].ident = u32::MAX;
    });
}

#[test]
fn corrupt_keyframes_are_rejected_and_keep_the_last_good_state() {
    assert_corrupt_hydration_keeps_last_good_state(|info| {
        info.keyframes[0].name = u32::MAX;
    });
}

#[test]
fn global_css_boolean_utility_values_run_the_utility_transform() {
    let config = create_config(json!({
        "utilities": {
            "flag": { "transform": { "kind": "js-callback", "id": "utilities.flag.transform" } }
        },
        "globalCss": {
            "html": { "flag": true },
            "body": { "flag": false }
        }
    }));
    let mut project = Project::new(pandacss_system::System::new(config.clone()).unwrap());
    let mut calls = Vec::new();
    let mut callback = |_: &str, _: &AtomValue, raw: &AtomValue| {
        calls.push(raw.clone());
        Ok(Some(Literal::Object(vec![(
            "display".into(),
            Literal::String("flex".into()),
        )])))
    };
    let snapshot = project.stylesheet_snapshots_with_utility_transform(&config, &mut callback, &[]);
    assert_eq!(snapshot.utility_styles.len(), 2);
    assert!(calls.contains(&AtomValue::Bool(true)));
    assert!(calls.contains(&AtomValue::Bool(false)));
}

#[test]
fn refreshing_after_a_parse_epoch_bump_uses_the_new_utility_transform() {
    let config = create_config(json!({
        "utilities": {
            "size": { "transform": { "kind": "js-callback", "id": "utilities.size.transform" } }
        },
        "theme": { "recipes": { "button": { "base": { "size": "4px" } } } }
    }));
    let mut project = Project::new(pandacss_system::System::new(config.clone()).unwrap());
    let source = "import { css } from '@panda/css'; import { button } from '@panda/recipes'; css({ size: '4px' }); button({})";
    let styles = |property: &str| {
        Some(Literal::Object(vec![(
            property.into(),
            Literal::String("4px".into()),
        )]))
    };
    let mut old = |_: &str, _: &AtomValue, _: &AtomValue| Ok(styles("width"));
    project.parse_file_with(
        "file.ts",
        source,
        ParseTransforms {
            utility: Some(&mut old),
            ..Default::default()
        },
    );
    project.parse_file_with(
        "other.ts",
        source,
        ParseTransforms {
            utility: Some(&mut old),
            ..Default::default()
        },
    );
    project.bump_parse_epoch();
    let mut new = |_: &str, _: &AtomValue, _: &AtomValue| Ok(styles("height"));
    project.refresh_file_with(
        "file.ts",
        source,
        ParseTransforms {
            utility: Some(&mut new),
            ..Default::default()
        },
    );
    project.refresh_file_with(
        "other.ts",
        source,
        ParseTransforms {
            utility: Some(&mut new),
            ..Default::default()
        },
    );
    let snapshot = project.stylesheet_snapshots(&config);
    let recipes = serde_json::to_string(&snapshot.encoded_recipes).unwrap();
    assert!(recipes.contains("height"), "{recipes}");
    assert!(!recipes.contains("width"), "{recipes}");
    assert_eq!(snapshot.utility_styles.len(), 1);
    assert!(
        snapshot
            .utility_styles
            .values()
            .all(|style| *style == styles("height").unwrap())
    );
}

#[test]
fn a_template_with_a_condition_gets_a_class_for_each_value() {
    let mut project = create_project(json!({}));
    project.parse_file(
        "app.ts",
        "import { css } from '@panda/css'; css({ width: `${open ? 8 : 4}px`, height: `${size}px` });",
    );
    let mut plain = create_project(json!({}));
    plain.parse_file(
        "app.ts",
        "import { css } from '@panda/css'; css({ width: '8px' }); css({ width: '4px' });",
    );

    assert_eq!(project.atoms(), plain.atoms());
}
