use crate::common::{artifact, file, paths, user_config};
use indoc::indoc;
use pandacss_codegen::{
    ArtifactFile, ArtifactGraph, ArtifactId, CodegenInput, CodegenOverlay, GenerateOptions,
};
use pandacss_config::{CodegenFormat, TypeData, UserConfig};

fn options() -> GenerateOptions {
    GenerateOptions {
        format: CodegenFormat::Ts,
        import_extensions: false,
    }
}

fn design_system_overlay() -> CodegenOverlay {
    CodegenOverlay {
        jsx: "@ds/jsx".into(),
        recipes: "@ds/recipes".into(),
        patterns: "@ds/patterns".into(),
        ..Default::default()
    }
}

fn input_with(config: UserConfig, overlay: CodegenOverlay) -> CodegenInput {
    CodegenInput {
        types: TypeData {
            recipes: config.recipe_type_data(),
            patterns: config.pattern_type_data(),
            ..TypeData::default()
        },
        config,
        overlay: Some(overlay),
        ..CodegenInput::default()
    }
}

fn recipes_config(recipes: &serde_json::Value) -> UserConfig {
    user_config(serde_json::json!({ "theme": { "recipes": recipes } }))
}

fn patterns_config(patterns: &serde_json::Value) -> UserConfig {
    user_config(serde_json::json!({
        "jsxFramework": "react",
        "patterns": patterns,
    }))
}

fn generate_with(config: UserConfig, overlay: CodegenOverlay) -> Vec<ArtifactFile> {
    ArtifactGraph
        .generate_all(&input_with(config, overlay), options())
        .into_iter()
        .flat_map(|artifact| artifact.files)
        .collect()
}

#[test]
fn design_system_consumer_still_emits_css_and_helpers_locally() {
    let artifacts = ArtifactGraph.generate_all(
        &input_with(UserConfig::default(), design_system_overlay()),
        options(),
    );

    assert!(!artifact(&artifacts, ArtifactId::Css).files.is_empty());
    assert!(!artifact(&artifacts, ArtifactId::Helpers).files.is_empty());
    assert!(file(artifact(&artifacts, ArtifactId::CssIndex), "css/index.ts").contains("./css"));
}

#[test]
fn app_recipes_are_emitted_and_design_system_recipes_reexported() {
    let config = recipes_config(&serde_json::json!({
        "button": { "className": "button" },
        "card": { "className": "card" },
    }));
    let mut overlay = design_system_overlay();
    overlay.owned_recipes = vec!["button".into()];
    overlay.virtualize_css = true;
    overlay.css = "@ds/css".into();
    overlay.helpers = "@ds/helpers".into();

    let artifacts = ArtifactGraph.generate_all(&input_with(config, overlay), options());
    let recipes = artifact(&artifacts, ArtifactId::Recipes);

    assert_eq!(
        paths(recipes),
        vec!["recipes/runtime.ts", "recipes/card.ts", "recipes/index.ts"]
    );
    assert_eq!(
        file(recipes, "recipes/index.ts"),
        indoc! {r"
        import type {} from '../types/register';

        export * from '@ds/recipes/button';
        export * from './card';
        "}
        .trim()
    );
    assert_eq!(
        file(recipes, "recipes/runtime.ts").trim(),
        "export * from '@ds/recipes/runtime';"
    );
}

#[test]
fn app_redefining_a_design_system_recipe_keeps_its_own_copy() {
    let config = recipes_config(&serde_json::json!({
        "button": { "className": "button" },
    }));
    // App redefined `button`, so it is excluded from owned_recipes (app wins).
    let overlay = design_system_overlay();

    let artifacts = ArtifactGraph.generate_all(&input_with(config, overlay), options());
    let recipes = artifact(&artifacts, ArtifactId::Recipes);

    assert_eq!(
        paths(recipes),
        vec![
            "recipes/runtime.ts",
            "recipes/button.ts",
            "recipes/index.ts"
        ]
    );
    assert_eq!(
        file(recipes, "recipes/index.ts"),
        "export * from './button';"
    );
}

#[test]
fn recipes_all_from_the_design_system_skip_the_local_runtime() {
    let config = recipes_config(&serde_json::json!({
        "button": { "className": "button" },
    }));
    let mut overlay = design_system_overlay();
    overlay.owned_recipes = vec!["button".into()];

    let artifacts = ArtifactGraph.generate_all(&input_with(config, overlay), options());
    let recipes = artifact(&artifacts, ArtifactId::Recipes);

    assert_eq!(paths(recipes), vec!["recipes/index.ts"]);
    assert_eq!(
        file(recipes, "recipes/index.ts"),
        "import type {} from '../types/register';\n\nexport * from '@ds/recipes/button';"
    );
}

#[test]
fn app_patterns_are_emitted_and_design_system_patterns_reexported() {
    let config = patterns_config(&serde_json::json!({
        "stack": { "properties": { "gap": { "property": "gap" } } },
        "grid": { "properties": { "gap": { "property": "gap" } } },
    }));
    let mut overlay = design_system_overlay();
    overlay.owned_patterns = vec!["stack".into()];

    let artifacts = ArtifactGraph.generate_all(&input_with(config, overlay), options());
    let patterns = artifact(&artifacts, ArtifactId::Patterns);

    assert_eq!(
        paths(patterns),
        vec![
            "patterns/runtime.ts",
            "patterns/grid.ts",
            "patterns/index.ts"
        ]
    );
    assert_eq!(
        file(patterns, "patterns/index.ts"),
        indoc! {r"
        import type {} from '../types/register';

        export * from '@ds/patterns/stack';
        export * from './grid';
        "}
        .trim()
    );
}

#[test]
fn jsx_components_of_design_system_patterns_are_reexported() {
    let config = patterns_config(&serde_json::json!({
        "stack": { "properties": { "gap": { "property": "gap" } } },
        "grid": { "properties": { "gap": { "property": "gap" } } },
    }));
    let mut overlay = design_system_overlay();
    overlay.owned_patterns = vec!["stack".into()];

    let artifacts = ArtifactGraph.generate_all(&input_with(config, overlay), options());

    // The generic jsx factory is still emitted locally.
    assert!(
        !artifact(&artifacts, ArtifactId::JsxFactory)
            .files
            .is_empty()
    );

    // Only the app pattern component is emitted; the DS one is re-exported.
    let jsx_patterns = artifact(&artifacts, ArtifactId::JsxPatterns);
    assert_eq!(paths(jsx_patterns), vec!["jsx/grid.ts"]);

    let index = file(artifact(&artifacts, ArtifactId::JsxIndex), "jsx/index.ts");
    assert!(index.contains("export * from '@ds/jsx/stack';"));
    assert!(index.contains("export * from './factory';"));
    assert!(index.contains("export * from './grid';"));
    assert!(!index.contains("export { Stack }"));
}

#[test]
fn app_redefining_a_design_system_pattern_keeps_its_jsx_component() {
    let config = patterns_config(&serde_json::json!({
        "stack": { "properties": { "gap": { "property": "gap" } } },
    }));
    // App redefined `stack`: excluded from owned_patterns, so it stays local.
    let overlay = design_system_overlay();

    let artifacts = ArtifactGraph.generate_all(&input_with(config, overlay), options());

    assert_eq!(
        paths(artifact(&artifacts, ArtifactId::JsxPatterns)),
        vec!["jsx/stack.ts"]
    );
    let index = file(artifact(&artifacts, ArtifactId::JsxIndex), "jsx/index.ts");
    assert!(index.contains("export * from './stack';"));
    assert!(!index.contains("from '@ds/jsx"));
}

#[test]
fn pure_consumer_reexports_the_whole_design_system_runtime() {
    let mut overlay = design_system_overlay();
    overlay.css = "@acme/ui/css".into();
    overlay.helpers = "@acme/ui/helpers".into();
    overlay.virtualize_helpers = true;
    overlay.virtualize_css = true;
    overlay.owned_recipes = vec!["button".into()];

    let config = user_config(serde_json::json!({
        "jsxFramework": "react",
        "theme": { "recipes": { "button": { "className": "button" } } },
    }));
    let files = generate_with(config, overlay);

    let helpers = files
        .iter()
        .find(|f| f.path == "helpers.ts")
        .expect("helpers barrel");
    assert_eq!(
        helpers.code.trim(),
        "import type {} from './types/register';\n\nexport * from '@acme/ui/helpers';"
    );
    assert!(!files.iter().any(|f| f.path == "css/css.ts"));
    assert!(!files.iter().any(|f| f.path == "css/cx.ts"));
    assert!(!files.iter().any(|f| f.path == "css/cva.ts"));
    assert!(!files.iter().any(|f| f.path == "css/sva.ts"));
    assert!(!files.iter().any(|f| f.path == "css/view-transition.ts"));
    assert!(!files.iter().any(|f| f.path == "css/first-that-works.ts"));
    assert!(!files.iter().any(|f| f.path == "css/conditions.ts"));

    let css_index = files
        .iter()
        .find(|f| f.path == "css/index.ts")
        .expect("css/index barrel");
    assert_eq!(
        css_index.code.trim(),
        indoc! {r"
        import type {} from '../types/register';

        export * from '@acme/ui/css/css';
        export * from '@acme/ui/css/cva';
        export * from '@acme/ui/css/cx';
        export * from '@acme/ui/css/sva';
        export * from '@acme/ui/css/view-transition';
        export * from '@acme/ui/css/position-try';
        export * from '@acme/ui/css/keyframes';
        export * from '@acme/ui/css/first-that-works';
        "}
        .trim()
    );

    assert!(!files.iter().any(|f| f.path == "recipes/runtime.ts"));

    for (path, source) in [
        ("jsx/factory.ts", "export * from '@ds/jsx/factory';"),
        ("jsx/helper.ts", "export * from '@ds/jsx/helper';"),
        (
            "jsx/is-valid-prop.ts",
            "export * from '@ds/jsx/is-valid-prop';",
        ),
        (
            "jsx/create-recipe-context.ts",
            "export * from '@ds/jsx/create-recipe-context';",
        ),
        (
            "jsx/create-slot-recipe-context.ts",
            "export * from '@ds/jsx/create-slot-recipe-context';",
        ),
    ] {
        let file = files
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("{path}"));
        assert_eq!(
            file.code.trim(),
            format!("import type {{}} from '../types/register';\n\n{source}")
        );
    }
}

#[test]
fn app_only_recipe_keeps_local_runtime_when_design_system_owns_none() {
    let mut overlay = design_system_overlay();
    overlay.css = "@acme/ui/css".into();
    overlay.helpers = "@acme/ui/helpers".into();
    overlay.virtualize_helpers = true;
    overlay.virtualize_css = true;

    let files = generate_with(
        recipes_config(&serde_json::json!({ "button": { "className": "button" } })),
        overlay,
    );

    let recipe_runtime = files
        .iter()
        .find(|f| f.path == "recipes/runtime.ts")
        .expect("recipes/runtime");
    assert!(recipe_runtime.code.contains("export function createRecipe"));
    assert!(
        !recipe_runtime
            .code
            .contains("export * from '@ds/recipes/runtime'")
    );
}

#[test]
fn redeclared_conditions_keep_conditions_and_css_local() {
    let mut overlay = design_system_overlay();
    overlay.css = "@acme/ui/css".into();
    overlay.helpers = "@acme/ui/helpers".into();
    overlay.virtualize_helpers = true;
    overlay.virtualize_css = false;

    let files = generate_with(
        recipes_config(&serde_json::json!({ "button": { "className": "button" } })),
        overlay,
    );

    assert!(files.iter().any(|f| f.path == "css/conditions.ts"));
    assert!(files.iter().any(|f| f.path == "css/cx.ts"));
    let helpers = files
        .iter()
        .find(|f| f.path == "helpers.ts")
        .expect("helpers barrel");
    assert_eq!(
        helpers.code.trim(),
        "import type {} from './types/register';\n\nexport * from '@acme/ui/helpers';"
    );

    let recipe_runtime = files
        .iter()
        .find(|f| f.path == "recipes/runtime.ts")
        .expect("recipes/runtime should still be emitted locally");
    assert!(
        recipe_runtime.code.contains("export function createRecipe"),
        "css not virtualized ⇒ full local recipe runtime, not a DS star barrel"
    );
    assert!(recipe_runtime.code.contains("@acme/ui/helpers"));
    assert!(recipe_runtime.code.contains("../css/conditions"));
}

#[test]
fn design_system_consumer_declarations_load_the_app_register_and_skip_runtime_types() {
    let mut overlay = design_system_overlay();
    overlay.css = "@acme/ui/css".into();
    overlay.virtualize_css = true;
    overlay.owned_recipes = vec!["button".into()];
    overlay.owned_patterns = vec!["row".into()];

    let config = user_config(serde_json::json!({
        "jsxFramework": "react",
        "theme": { "recipes": { "button": { "className": "button" }, "pill": { "className": "pill" } } },
        "patterns": { "row": { "properties": {} }, "stack": { "properties": {} } },
    }));
    let files: Vec<ArtifactFile> = ArtifactGraph
        .generate_all(
            &input_with(config, overlay),
            GenerateOptions {
                format: CodegenFormat::Mjs,
                import_extensions: false,
            },
        )
        .into_iter()
        .flat_map(|artifact| artifact.files)
        .collect();
    let code = |path: &str| {
        files
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("{path} missing"))
            .code
            .clone()
    };

    assert!(code("css/index.d.ts").starts_with("import type {} from '../types/register';"));
    assert!(code("recipes/index.d.ts").starts_with("import type {} from '../types/register';"));
    assert!(code("patterns/index.d.ts").starts_with("import type {} from '../types/register';"));
    assert!(!code("css/index.mjs").contains("types/register"));
    assert_eq!(
        code("recipes/runtime.mjs").trim(),
        "export * from '@ds/recipes/runtime';"
    );
    assert_eq!(
        code("patterns/runtime.mjs").trim(),
        "export * from '@ds/patterns/runtime';"
    );
    assert!(!files.iter().any(|f| f.path == "recipes/runtime.d.ts"));
    assert!(!files.iter().any(|f| f.path == "patterns/runtime.d.ts"));

    let mut overlay = design_system_overlay();
    overlay.css = "@acme/ui/css".into();
    overlay.virtualize_css = true;
    let with_extensions = ArtifactGraph.generate_all(
        &input_with(UserConfig::default(), overlay),
        GenerateOptions {
            format: CodegenFormat::Js,
            import_extensions: true,
        },
    );
    assert!(
        file(
            artifact(&with_extensions, ArtifactId::CssIndex),
            "css/index.d.ts"
        )
        .starts_with("import type {} from '../types/register.js';")
    );
}
