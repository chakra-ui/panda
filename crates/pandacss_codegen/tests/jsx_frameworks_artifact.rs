use crate::common::{artifact, file, paths, user_config};
use pandacss_codegen::{ArtifactGraph, ArtifactId, CodegenContext, GenerateOptions};
use pandacss_config::{CodegenFormat, JsxStylePropsConfig, UserConfig};

fn config(framework: &str) -> UserConfig {
    user_config(serde_json::json!({
        "jsxFramework": framework,
        "jsxFactory": "panda",
        "utilities": {
            "backgroundColor": { "className": "bg", "values": "colors" }
        },
        "patterns": {
            "stack": {
                "jsxName": "Stack",
                "jsxElement": "section",
                "properties": {
                    "gap": { "property": "gap" },
                    "direction": { "property": "flexDirection" }
                }
            }
        }
    }))
}

#[test]
fn emits_pattern_jsx_for_non_react_frameworks() {
    for (framework, import_marker, runtime_marker, type_marker) in [
        (
            "preact",
            "from 'preact';",
            "forwardRef(function Stack",
            "import type { FunctionComponent } from 'preact';",
        ),
        (
            "solid",
            "from 'solid-js';",
            "createComponent(panda[\"section\"], mergedProps)",
            "import type { Component } from 'solid-js';",
        ),
        (
            "solid-v2",
            "from 'solid-js';",
            "createComponent(panda[\"section\"], merge(",
            "import type { Component } from 'solid-js';",
        ),
        (
            "vue",
            "from 'vue';",
            "defineComponent({",
            "import type { FunctionalComponent } from 'vue';",
        ),
    ] {
        let artifacts = ArtifactGraph.generate_all(
            CodegenContext::config_only(&config(framework)),
            GenerateOptions::default(),
        );
        let patterns = artifact(&artifacts, ArtifactId::JsxPatterns);

        assert_eq!(paths(patterns), vec!["jsx/stack.mjs", "jsx/stack.d.ts"]);

        let code = file(patterns, "jsx/stack.mjs");
        let dts = file(patterns, "jsx/stack.d.ts");

        assert!(
            code.contains(import_marker),
            "{framework} pattern import missing"
        );
        assert!(
            code.contains(runtime_marker),
            "{framework} pattern runtime missing"
        );
        assert!(
            code.contains("stack.raw(patternProps)")
                || code.contains("stackRaw(patternProps)")
                || code.contains("stackRaw(props)")
                || code.contains("stackRaw(patternProps())")
        );
        assert!(!code.starts_with("\"use client\";"));
        assert!(
            dts.contains(type_marker),
            "{framework} pattern type import missing"
        );
        assert!(dts.contains("export declare const Stack"));
    }
}

#[test]
fn emits_recipe_contexts_for_supported_non_react_frameworks() {
    for (framework, recipe_import, recipe_marker, slot_marker, type_marker) in [
        (
            "preact",
            "from 'preact';",
            "forwardRef(function WithContext",
            "forwardRef(function WithProvider",
            "ElementType, JsxFactoryOptions, UnstyledProps, WithForwardedProps } from '../types/jsx'",
        ),
        (
            "solid",
            "from 'solid-js/web';",
            "createComponent(StyledComponent, props)",
            "createMemo(() =>",
            "import type { Accessor, Component, ComponentProps, ContextProviderComponent } from 'solid-js'",
        ),
        (
            "solid-v2",
            "from 'solid-js';",
            "PropsProvider: PropsContext,",
            "createComponent(SlotStylesContext, {",
            "import type { Accessor, Component, ContextProviderComponent } from 'solid-js'",
        ),
        (
            "vue",
            "from 'vue';",
            "const PropsContext = Symbol('PropsContext')",
            "provide(SlotStylesContext, resolvedSlots)",
            "UnstyledProps, VModelProps, WithForwardedProps } from '../types/jsx'",
        ),
    ] {
        let artifacts = ArtifactGraph.generate_all(
            CodegenContext::config_only(&config(framework)),
            GenerateOptions::default(),
        );
        let recipe = artifact(&artifacts, ArtifactId::JsxCreateRecipeContext);
        let slot_recipe = artifact(&artifacts, ArtifactId::JsxCreateSlotRecipeContext);
        let index = file(artifact(&artifacts, ArtifactId::JsxIndex), "jsx/index.mjs");

        assert_eq!(
            paths(recipe),
            vec![
                "jsx/create-recipe-context.mjs",
                "jsx/create-recipe-context.d.ts"
            ]
        );
        assert_eq!(
            paths(slot_recipe),
            vec![
                "jsx/create-slot-recipe-context.mjs",
                "jsx/create-slot-recipe-context.d.ts"
            ]
        );

        let recipe_code = file(recipe, "jsx/create-recipe-context.mjs");
        let slot_code = file(slot_recipe, "jsx/create-slot-recipe-context.mjs");
        let slot_dts = file(slot_recipe, "jsx/create-slot-recipe-context.d.ts");

        assert!(
            recipe_code.contains(recipe_import),
            "{framework} recipe context import missing"
        );
        assert!(
            recipe_code.contains(recipe_marker),
            "{framework} recipe context runtime missing"
        );
        assert!(
            slot_code.contains(slot_marker),
            "{framework} slot recipe context runtime missing"
        );
        assert!(
            slot_dts.contains(type_marker),
            "{framework} slot recipe context types missing"
        );
        assert!(recipe_code.contains("from './helper'"));
        assert!(slot_code.contains("from './helper'"));
        assert!(
            slot_code.contains("data-slot"),
            "{framework} slot recipe context data-slot missing"
        );
        assert!(index.contains("export * from './create-recipe-context'"));
        assert!(index.contains("export * from './create-slot-recipe-context'"));
        assert!(!recipe_code.starts_with("\"use client\";"));
        assert!(!slot_code.starts_with("\"use client\";"));
    }
}

#[test]
fn non_react_slot_recipe_contexts_preserve_style_prop_modes() {
    for (framework, marker) in [
        ("preact", "css.raw(slotStyles, restProps.css)"),
        ("solid", "css.raw(slotStyles(), local.css)"),
        ("solid-v2", "css.raw(slotStyles(), props.css)"),
        ("vue", "css.raw(slotStyles, restProps.css)"),
    ] {
        let mut config = config(framework);
        config.jsx_style_props = Some(JsxStylePropsConfig::Minimal);
        let artifacts = ArtifactGraph.generate_all(
            CodegenContext::config_only(&config),
            GenerateOptions::default(),
        );
        let code = file(
            artifact(&artifacts, ArtifactId::JsxCreateSlotRecipeContext),
            "jsx/create-slot-recipe-context.mjs",
        );

        assert!(
            code.contains(marker),
            "{framework} slot recipe context style prop mode missing"
        );
    }
}

#[test]
fn solid_slot_recipe_context_supports_function_default_props() {
    let artifacts = ArtifactGraph.generate_all(
        CodegenContext::config_only(&config("solid")),
        GenerateOptions::default(),
    );
    let code = file(
        artifact(&artifacts, ArtifactId::JsxCreateSlotRecipeContext),
        "jsx/create-slot-recipe-context.mjs",
    );

    assert!(code.contains("const createDefaultProps = (options) => {"));
    assert!(code.contains("const defaults = options?.defaultProps"));
    assert!(
        code.contains("typeof defaults === 'function' ? createMemo(defaults) : () => defaults")
    );
    assert!(code.contains("options?.defaultProps ? mergeProps(defaultProps, props) : props"));
    assert!(code.contains(
        "resolveSlotProps(withDefaultProps(propsWithoutChildren, options, defaultProps), resolvedSlots, slot, forwardsSlotStyles(options))"
    ));
    assert!(!code.contains("...restProps"));
    assert!(code.contains("return local.children ?? defaultProps()?.children"));
    assert!(code.contains("const forwardedProps = {}"));
    assert!(code.contains("Object.defineProperty(forwardedProps, key, { get: () => variantProps[key], enumerable: true })"));
    assert!(code.contains("mergeProps(resolvedProps, forwardedProps, {"));
    assert!(code.contains("styles._classNameMap = slotRecipeFn.classNameMap"));
    assert!(code.contains("return cx(own, resolvedSlots()._classNameMap?.[slot])"));
    assert!(code.contains("value: resolvedSlots,"));
    assert!(!code.contains("resolvedSlots._classNameMap"));
    assert!(!code.contains("options?.defaultProps?.class"));
}

#[test]
fn solid_runtime_splits_style_props_live_and_renders_root_tags() {
    let artifacts = ArtifactGraph.generate_all(
        CodegenContext::config_only(&config("solid")),
        GenerateOptions::default(),
    );
    let factory = file(
        artifact(&artifacts, ArtifactId::JsxFactory),
        "jsx/factory.mjs",
    );
    let slot = file(
        artifact(&artifacts, ArtifactId::JsxCreateSlotRecipeContext),
        "jsx/create-slot-recipe-context.mjs",
    );
    let pattern = file(
        artifact(&artifacts, ArtifactId::JsxPatterns),
        "jsx/stack.mjs",
    );

    assert!(factory.contains("splitProps as splitPropsBy } from '../helpers';"));
    assert!(factory.contains("splitPropsBy(bProps, (prop) => isCssProperty(prop))"));
    assert!(!factory.contains("splitProps(bProps, cssPropKeys())"));
    assert!(slot.contains("import { Dynamic, createComponent, mergeProps } from 'solid-js/web';"));
    assert!(
        slot.contains("createComponent(Dynamic, mergeProps(rootProps, { component: Component }))")
    );
    assert!(!pattern.contains("__PURE__"));
}

#[test]
fn emits_object_jsx_factory_for_non_react_frameworks() {
    for (framework, import_marker, runtime_marker, type_marker) in [
        (
            "preact",
            "from 'preact';",
            "forwardRef(function PandaComponent",
            "import type { ComponentProps, JSX } from 'preact';",
        ),
        (
            "solid",
            "from 'solid-js';",
            "createComponent(",
            "import type { Accessor, Component, ComponentProps, JSX } from 'solid-js';",
        ),
        (
            "solid-v2",
            "from '@solidjs/web';",
            "Dynamic,\n      merge(() => normalizeHTMLProps(htmlProps), elementProps, {",
            "import type { ComponentProps, JSX } from '@solidjs/web';",
        ),
        (
            "vue",
            "from 'vue';",
            "defineComponent({",
            "import type { Component, FunctionalComponent, NativeElements } from 'vue';",
        ),
    ] {
        let artifacts = ArtifactGraph.generate_all(
            CodegenContext::config_only(&config(framework)),
            GenerateOptions::default(),
        );
        let factory = artifact(&artifacts, ArtifactId::JsxFactory);
        let helper = artifact(&artifacts, ArtifactId::JsxHelper);
        let types = artifact(&artifacts, ArtifactId::Types);

        assert_eq!(paths(factory), vec!["jsx/factory.mjs", "jsx/factory.d.ts"]);
        assert_eq!(paths(helper), vec!["jsx/helper.mjs", "jsx/helper.d.ts"]);
        let code = file(factory, "jsx/factory.mjs");
        let helper_code = file(helper, "jsx/helper.mjs");
        let jsx = file(types, "types/jsx.d.ts");

        assert!(
            code.contains(import_marker),
            "{framework} factory import missing"
        );
        assert!(
            code.contains(runtime_marker),
            "{framework} runtime marker missing"
        );
        assert!(code.contains("from './helper'"));
        assert!(
            helper_code.contains("function splitJsxProps")
                || helper_code.contains("function splitStyleProps")
        );
        assert!(helper_code.contains("serializeSplitStyles"));
        assert!(code.contains("__getCompoundVariantClasses__"));
        assert!(jsx.contains(type_marker), "{framework} type import missing");
        assert!(jsx.contains("export type Panda = JsxFactory & JsxElements"));
        assert!(jsx.contains("  __styled?: PandaComponentArgs<T, P> | undefined\n}"));
        assert!(!jsx.contains("T extends PandaComponent<infer A, infer B>"));
        assert!(jsx.contains("= '__styled' extends keyof T\n"));
        assert_eq!(
            jsx.contains("[K in [T, P] extends [T, P] ? 'known' : 'generic']?: never"),
            framework == "preact",
            "{framework} props comparison marker"
        );
        assert!(jsx.contains("= Extract<F, keyof JsxStyleProps> & keyof ComponentProps<T>\n"));
    }
}

#[test]
fn types_index_reexports_jsx_for_non_react_frameworks() {
    for framework in ["preact", "solid", "solid-v2", "vue"] {
        let artifacts = ArtifactGraph.generate_all(
            CodegenContext::config_only(&config(framework)),
            GenerateOptions {
                format: CodegenFormat::Ts,
                ..GenerateOptions::default()
            },
        );
        let types = artifact(&artifacts, ArtifactId::Types);

        assert!(
            file(types, "types/index.ts").contains("export type * from './jsx';"),
            "types/index.ts should re-export ./jsx for {framework}"
        );
    }
}

#[test]
fn solid_v2_emits_no_solid_1_apis() {
    let artifacts = ArtifactGraph.generate_all(
        CodegenContext::config_only(&config("solid-v2")),
        GenerateOptions::default(),
    );

    for id in [
        ArtifactId::JsxFactory,
        ArtifactId::JsxPatterns,
        ArtifactId::JsxCreateRecipeContext,
        ArtifactId::JsxCreateSlotRecipeContext,
        ArtifactId::Types,
    ] {
        for out in &artifact(&artifacts, id).files {
            for removed in [
                "solid-js/web",
                "mergeProps",
                "splitProps(props",
                ".Provider",
            ] {
                assert!(
                    !out.code.contains(removed),
                    "{} still uses {removed}",
                    out.path
                );
            }
        }
    }

    let jsx = file(artifact(&artifacts, ArtifactId::Types), "types/jsx.d.ts");
    assert!(jsx.contains("= Extract<F, keyof JsxStyleProps> & keyof ComponentProps<T>"));
}

#[test]
fn solid_v2_slot_context_reads_variants_through_props() {
    let artifacts = ArtifactGraph.generate_all(
        CodegenContext::config_only(&config("solid-v2")),
        GenerateOptions::default(),
    );
    let context = file(
        artifact(&artifacts, ArtifactId::JsxCreateSlotRecipeContext),
        "jsx/create-slot-recipe-context.mjs",
    );

    assert!(!context.contains("splitVariantProps(props)"));
    assert!(context.contains("variantProps[key] = props[key]"));
    assert!(context.contains("import { Dynamic } from '@solidjs/web';"));
    assert!(!context.contains("Component as Component<Props>"));
    assert!(context.contains("component: Component,"));
}

#[test]
fn solid_v2_factory_and_slot_context_preserve_class_values() {
    let mut config = config("solid-v2");
    config.jsx_style_props = Some(JsxStylePropsConfig::None);
    let artifacts = ArtifactGraph.generate_all(
        CodegenContext::config_only(&config),
        GenerateOptions::default(),
    );
    let helper = file(
        artifact(&artifacts, ArtifactId::JsxHelper),
        "jsx/helper.mjs",
    );
    let factory = file(
        artifact(&artifacts, ArtifactId::JsxFactory),
        "jsx/factory.mjs",
    );
    let context = file(
        artifact(&artifacts, ArtifactId::JsxCreateSlotRecipeContext),
        "jsx/create-slot-recipe-context.mjs",
    );

    assert!(helper.contains("return before || after ? [before, classes, after] : classes"));
    assert!(helper.contains("String(value)"));
    assert!(
        factory.contains("mergeSolidClass(classes(), mergedProps.class, mergedProps.className)")
    );
    assert!(context.contains("mergeSolidClass(slotStyles(), props.class)"));
    assert!(context.contains("mergeSolidClass(css(slotStyles()), props.class)"));
    assert!(
        context.contains("mergeSolidClass(undefined, own, resolvedSlots()._classNameMap?.[slot])")
    );
    assert!(!context.contains("...restProps"));
}

#[test]
fn solid_v2_pattern_components_read_css_without_tracking_other_props() {
    for mode in [JsxStylePropsConfig::Minimal, JsxStylePropsConfig::None] {
        let mut config = config("solid-v2");
        config.jsx_style_props = Some(mode);
        let artifacts = ArtifactGraph.generate_all(
            CodegenContext::config_only(&config),
            GenerateOptions::default(),
        );
        let stack = file(
            artifact(&artifacts, ArtifactId::JsxPatterns),
            "jsx/stack.mjs",
        );

        assert!(stack.contains("merge(restProps, { get css() {"), "{stack}");
    }
}

#[test]
fn solid_v2_pattern_components_have_no_misplaced_pure_annotation() {
    let artifacts = ArtifactGraph.generate_all(
        CodegenContext::config_only(&config("solid-v2")),
        GenerateOptions::default(),
    );
    let stack = file(
        artifact(&artifacts, ArtifactId::JsxPatterns),
        "jsx/stack.mjs",
    );

    assert!(stack.contains("export const Stack = function Stack(props)"));
    assert!(!stack.contains("/* @__PURE__ */ function"));
}

#[test]
fn ts_recipe_contexts_type_check_for_every_framework() {
    for framework in ["react", "preact", "vue", "solid", "solid-v2"] {
        let artifacts = ArtifactGraph.generate_all(
            CodegenContext::config_only(&config(framework)),
            GenerateOptions {
                format: CodegenFormat::Ts,
                ..GenerateOptions::default()
            },
        );
        let recipe = artifact(&artifacts, ArtifactId::JsxCreateRecipeContext);
        let slot = artifact(&artifacts, ArtifactId::JsxCreateSlotRecipeContext);
        let helper = artifact(&artifacts, ArtifactId::JsxHelper);
        let code = |artifact: &pandacss_codegen::Artifact| {
            artifact
                .files
                .iter()
                .map(|file| file.code.as_str())
                .collect::<String>()
        };

        assert!(
            code(recipe).contains("options as ContextFactoryOptions | undefined"),
            "{framework} recipe context options cast"
        );
        assert!(
            code(slot).contains("_classNameMap?: Record<string, string> | undefined"),
            "{framework} slot styles type"
        );
        assert!(
            !code(slot).contains("options as JsxFactoryOptions<Props>"),
            "{framework} slot context options cast"
        );
        assert!(
            !code(helper).contains("captureStackTrace"),
            "{framework} helper needs @types/node"
        );
    }
}
