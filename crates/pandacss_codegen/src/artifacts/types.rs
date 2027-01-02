//! The `types/*` artifacts: the `.d.ts` surface a user's editor sees, derived
//! from the config's [`TypeData`](pandacss_config::TypeData).

mod data_type;
mod jsx_types;
mod pattern_types;
mod recipe_types;
mod strict_props;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;

use pandacss_config::{
    ConditionTypeData, JsxFramework, JsxStylePropsConfig, PatternPropertyTypeKind, PrimitiveType,
    TokenTypeData, UtilityPropertyTypeData, UtilityTypeData, ValueTypePart,
};

use crate::{
    Artifact, ArtifactFile, ArtifactId, CodegenContext, ConfigDependency, DependencySet,
    ExportDecl, ImportDecl, ImportKind, ImportSpecifier, Item, ItemNode, Module,
    graph::{GenerateOptions, emit_module_files},
};

use super::ts_string::{
    quote_member, string_literal, string_union, string_union_with_fallback, type_raw,
};

pub(crate) use recipe_types::concrete_recipe_types;

#[must_use]
pub fn generate(
    ctx: CodegenContext<'_>,
    options: GenerateOptions,
    dependencies: DependencySet,
) -> Artifact {
    Artifact {
        id: ArtifactId::Types,
        dependencies,
        files: files(ctx, options),
    }
}

#[must_use]
pub fn files(ctx: CodegenContext<'_>, options: GenerateOptions) -> Vec<ArtifactFile> {
    let mut files = Vec::new();

    files.extend(emit_type_file(
        "types/tokens",
        &tokens_module(&ctx.types.tokens),
        options,
        DependencySet::from_slice(&[
            ConfigDependency::CodegenFormat,
            ConfigDependency::CodegenImportExtensions,
            ConfigDependency::Tokens,
            ConfigDependency::Themes,
        ]),
    ));

    files.extend(emit_type_file(
        "types/register",
        &register_module(&ctx.types.tokens, ctx.config.design_system.as_deref()),
        options,
        DependencySet::from_slice(&[
            ConfigDependency::CodegenFormat,
            ConfigDependency::CodegenImportExtensions,
            ConfigDependency::DesignSystem,
            ConfigDependency::Tokens,
        ]),
    ));

    files.extend(emit_type_file(
        "types/system",
        &system_module(
            &ctx.types.conditions,
            &ctx.types.utilities,
            &ctx.types.keyframes.keys,
            ctx.types.options,
        ),
        options,
        DependencySet::from_slice(&[
            ConfigDependency::CodegenFormat,
            ConfigDependency::CodegenImportExtensions,
            ConfigDependency::Conditions,
            ConfigDependency::Tokens,
            ConfigDependency::Utilities,
        ]),
    ));

    files.extend(emit_type_file(
        "types/pattern",
        &pattern_types::module(),
        options,
        DependencySet::from_slice(&[
            ConfigDependency::CodegenFormat,
            ConfigDependency::CodegenImportExtensions,
            ConfigDependency::Patterns,
            ConfigDependency::Tokens,
            ConfigDependency::Utilities,
        ]),
    ));

    files.extend(emit_type_file(
        "types/recipe",
        &recipe_types::module(),
        options,
        DependencySet::from_slice(&[
            ConfigDependency::CodegenFormat,
            ConfigDependency::CodegenImportExtensions,
        ]),
    ));

    if ctx
        .config
        .jsx_framework
        .as_ref()
        .is_some_and(JsxFramework::is_known)
    {
        files.extend(emit_type_file(
            "types/jsx",
            &jsx_types::module(ctx),
            options,
            DependencySet::from_slice(&[
                ConfigDependency::CodegenFormat,
                ConfigDependency::CodegenImportExtensions,
                ConfigDependency::JsxFactory,
                ConfigDependency::JsxFramework,
                ConfigDependency::JsxStyleProps,
            ]),
        ));
    }

    files.extend(emit_type_file(
        "types/index",
        &index_module(ctx),
        options,
        DependencySet::from_slice(&[
            ConfigDependency::CodegenFormat,
            ConfigDependency::CodegenImportExtensions,
            ConfigDependency::Conditions,
            ConfigDependency::JsxFactory,
            ConfigDependency::JsxFramework,
            ConfigDependency::Patterns,
            ConfigDependency::Recipes,
            ConfigDependency::Tokens,
            ConfigDependency::Utilities,
        ]),
    ));

    files
}

fn emit_type_file(
    stem: &str,
    module: &Module,
    options: GenerateOptions,
    dependencies: DependencySet,
) -> Vec<ArtifactFile> {
    emit_module_files(
        stem,
        module,
        options.format,
        false,
        options.import_extensions,
        dependencies,
    )
}

fn condition_type_parts(
    data: &ConditionTypeData,
    options: pandacss_config::TypegenOptions,
) -> Vec<String> {
    let condition_members = data
        .keys
        .iter()
        .map(|key| format!("  {key:?}: string"))
        .collect::<Vec<_>>()
        .join("\n");
    let breakpoint_members = data
        .breakpoints
        .iter()
        .map(|key| format!("  {key:?}: string"))
        .collect::<Vec<_>>()
        .join("\n");
    let container_name = string_union_with_fallback(&data.containers, "AnyString");

    // PORT NOTE: v1's `undefined` array member only leaked in via csstype's optional-property fallback, which strictTokens dropped.
    let array_member = if options.strict_tokens {
        "Array<T | null>"
    } else {
        "Array<T | null | undefined>"
    };

    vec![format!(
        "interface LocalConditions {{\n{condition_members}\n}}\n\n\
         export interface Conditions extends Registered<\"Conditions\", LocalConditions> {{}}\n\n\
         interface LocalBreakpoints {{\n{breakpoint_members}\n}}\n\n\
         export interface Breakpoints extends Registered<\"Breakpoints\", LocalBreakpoints> {{}}\n\n\
         export type ContainerName = Registered<\"ContainerName\", {container_name}>\n\
         export type CssContainer = ContainerName | `${{ContainerName}} / inline-size` | `${{ContainerName}} / size` | AnyString\n\n\
         export type Condition = keyof Conditions\n\n\
         export type ConditionalValue<T> =\n  | T\n  | {array_member}\n  | {{ [K in Condition]?: ConditionalValue<T> }}\n  | undefined"
    )]
}

fn tokens_module(data: &TokenTypeData) -> Module {
    let mut parts = Vec::new();

    if data.categories.is_empty() {
        parts.push(registered_type("Token", "string"));
        parts.push(registered_type("ColorOpacityModifier", "`${number}`"));
        parts.push(registered_type("ColorOpacityToken", "never"));
        parts.push(registered_interface("Tokens", ""));
    } else {
        for category in data.categories.values() {
            parts.push(registered_type(
                &category.type_name,
                &string_union(&category.values, "string"),
            ));
        }

        let members = data
            .categories
            .values()
            .map(|category| format!("  {}: {}", quote_member(&category.name), category.type_name))
            .collect::<Vec<_>>()
            .join("\n");
        parts.push(registered_interface("Tokens", &members));

        let token = data
            .categories
            .values()
            .map(|category| format!("`{}.${{{}}}`", category.name, category.type_name))
            .collect::<Vec<_>>()
            .join(" | ");
        parts.push(registered_type("Token", &token));

        let opacity_modifier = data
            .categories
            .values()
            .find(|category| category.name == "opacity")
            .map_or_else(
                || "`${number}`".to_owned(),
                |category| format!("`${{number}}` | {}", category.type_name),
            );
        parts.push(registered_type("ColorOpacityModifier", &opacity_modifier));

        let color_opacity_token = data
            .categories
            .values()
            .find(|category| category.name == "colors")
            .map_or_else(
                || "never".to_owned(),
                |category| {
                    format!(
                        "`colors.${{{}}}/${{ColorOpacityModifier}}`",
                        category.type_name
                    )
                },
            );
        parts.push(registered_type("ColorOpacityToken", &color_opacity_token));
    }

    parts.push("export type TokenPath = Token | ColorOpacityToken".to_owned());

    if data.color_palettes.is_empty() {
        parts.push(registered_type("ColorPalette", "string"));
    } else {
        parts.push(registered_type(
            "ColorPalette",
            &string_union(&data.color_palettes, "string"),
        ));
    }

    parts.push(
        "export type TokenValue<T extends string> = T extends keyof Tokens ? Tokens[T] : never"
            .to_owned(),
    );

    Module::new()
        .with_import(ImportDecl::ty(["Registered"], "./register"))
        .with_item(type_raw(parts.join("\n\n")))
}

fn registered_type(name: &str, local: &str) -> String {
    format!("export type {name} = Registered<\"{name}\", {local}>")
}

fn registered_interface(name: &str, members: &str) -> String {
    let body = if members.is_empty() {
        "{}".to_owned()
    } else {
        format!("{{\n{members}\n}}")
    };
    format!(
        "interface Local{name} {body}\n\nexport interface {name} extends Registered<\"{name}\", Local{name}> {{}}"
    )
}

/// `Register` lets an app that consumes this styled-system as a design system swap in its own
/// types, so app styles and design-system components share one `SystemStyleObject`.
fn register_module(tokens: &TokenTypeData, design_system: Option<&str>) -> Module {
    let mut token_names = vec![
        "Tokens".to_owned(),
        "Token".to_owned(),
        "ColorOpacityModifier".to_owned(),
        "ColorOpacityToken".to_owned(),
        "ColorPalette".to_owned(),
    ];
    token_names.extend(
        tokens
            .categories
            .values()
            .map(|category| category.type_name.clone()),
    );
    let system_names = [
        "Conditions",
        "Breakpoints",
        "ContainerName",
        "SystemProperties",
    ];

    let members = system_names
        .iter()
        .map(|name| (*name).to_owned())
        .chain(token_names.iter().cloned())
        .map(|name| format!("  {name}: {name}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut code = format!(
        "export interface Register {{}}\n\n\
         export type Registered<K extends PropertyKey, Local> = Register extends {{ system: infer System }}\n  \
         ? K extends keyof System\n    ? System[K]\n    : Local\n  : Local\n\n\
         export interface PandaSystem {{\n{members}\n}}"
    );
    if let Some(design_system) = design_system {
        // The import loads the design system's types, so a stacked design system's own
        // registration applies even when the app imports nothing else from it.
        let types = string_literal(&format!("{design_system}/types"));
        let _ = write!(
            code,
            "\n\nimport type {{}} from {types}\n\ndeclare module {types} {{\n  interface Register {{\n    system: PandaSystem\n  }}\n}}"
        );
    }

    Module::new()
        .with_import(ImportDecl::ty(system_names, "./system"))
        .with_import(ImportDecl {
            kind: ImportKind::Type,
            specifiers: token_names
                .into_iter()
                .map(ImportSpecifier::Named)
                .collect(),
            source: "./tokens".into(),
        })
        .with_item(type_raw(code))
}

fn value_alias_parts(
    data: &UtilityTypeData,
    keyframes: &[String],
    options: pandacss_config::TypegenOptions,
) -> Vec<String> {
    let strict = options.strict_tokens || options.strict_property_values;

    let mut keyframe_names = keyframes.to_vec();
    keyframe_names.sort_unstable();
    keyframe_names.dedup();

    // Color-opacity / important modifiers are only reachable from strict aliases.
    let escape_hatch = if strict {
        "type WithColorOpacityModifier<T> = [T] extends [string] ? `${T}/${string}` & { __colorOpacityModifier?: true } : never\n\n\
         type ImportantMark = \"!\" | \"!important\"\n\
         type WhitespaceImportant = ` ${ImportantMark}`\n\
         type Important = ImportantMark | WhitespaceImportant\n\
         type WithImportant<T> = [T] extends [string] ? `${T}${Important}` & { __important?: true } : never\n\n\
         export type WithEscapeHatch<T> = T | `[${string}]` | WithColorOpacityModifier<T> | WithImportant<T>"
            .to_owned()
    } else {
        "export type WithEscapeHatch<T> = T | `[${string}]`".to_owned()
    };

    let mut parts = vec![
        "export type AnyString = string & {}".to_owned(),
        "export type AnyNumber = number & {}".to_owned(),
        "export type CssVars = `var(--${string})`".to_owned(),
        escape_hatch,
        "export type OnlyKnown<Value> = Value extends boolean ? Value : Value extends `${infer _}` ? Value : never".to_owned(),
    ];

    let strict_entries = strict_alias_entries(data);
    let needed_aliases = needed_utility_aliases(data, options);

    for alias in data.aliases.values() {
        if !needed_aliases.contains(alias.name.as_str()) {
            continue;
        }
        let alias_parts = expand_keyframe_parts(&alias.parts, &keyframe_names);
        parts.push(format!(
            "export type {} = {}",
            alias.name,
            value_alias_type(
                &alias_parts,
                options,
                strict_entries.get(alias.name.as_str()).copied()
            )
        ));
    }

    parts
}

fn expand_keyframe_parts(parts: &[ValueTypePart], keyframe_names: &[String]) -> Vec<ValueTypePart> {
    if !parts.iter().any(
        |part| matches!(part, ValueTypePart::TokenCategory(category) if category == "keyframes"),
    ) {
        return parts.to_vec();
    }

    let mut expanded = Vec::with_capacity(parts.len() + keyframe_names.len());
    for part in parts {
        match part {
            ValueTypePart::TokenCategory(category) if category == "keyframes" => {
                expanded.extend(keyframe_names.iter().cloned().map(ValueTypePart::Literal));
            }
            other => expanded.push(other.clone()),
        }
    }
    expanded
}

/// Maps each utility value alias to its native CSS property entry, for default-mode `strict_props` inheritance.
fn strict_alias_entries(
    data: &UtilityTypeData,
) -> std::collections::BTreeMap<&str, &'static strict_props::PropertyValueEntry> {
    let mut entries = std::collections::BTreeMap::new();
    for property in data.properties.values() {
        if property.token_category.is_some() {
            continue;
        }
        let css_property = property.css_property.as_deref().unwrap_or(&property.name);
        if let Some(entry) = strict_props::property_value_entry(css_property) {
            entries.insert(property.alias.as_str(), entry);
        }
    }
    entries
}

fn native_css_property_value_type(name: &str, options: pandacss_config::TypegenOptions) -> String {
    let Some(entry) = strict_props::property_value_entry(name) else {
        return "CssAny".into();
    };

    if should_strict_narrow_native_property(name, entry, options) {
        return strict_property_value_type(entry, &[], None);
    }

    css_property_member_value(entry)
}

fn should_strict_narrow_native_property(
    name: &str,
    entry: &strict_props::PropertyValueEntry,
    options: pandacss_config::TypegenOptions,
) -> bool {
    if options.strict_property_values && strict_props::is_strict_property_list(name) {
        return true;
    }

    options.strict_tokens
        && strict_props::is_strict_property_list(name)
        && matches!(entry.keywords_open(), Some(false))
}

const STRICT_TOKEN_KEYWORDS: &[(&str, &[&str])] = &[
    ("animationName", &["none"]),
    ("backdropFilter", &["none"]),
    ("boxShadow", &["none"]),
    ("fill", &["none"]),
    ("filter", &["none"]),
    (
        "flexBasis",
        &[
            "auto",
            "content",
            "fit-content",
            "max-content",
            "min-content",
        ],
    ),
    (
        "float",
        &["inline-end", "inline-start", "left", "none", "right"],
    ),
    ("gridAutoColumns", &["auto", "max-content", "min-content"]),
    ("gridAutoRows", &["auto", "max-content", "min-content"]),
    ("maxBlockSize", &["none"]),
    ("maxHeight", &["none"]),
    ("maxInlineSize", &["none"]),
    ("maxWidth", &["none"]),
    ("rotate", &["none"]),
    ("scale", &["none"]),
    ("stroke", &["none"]),
    ("textShadow", &["none"]),
    ("transitionProperty", &["all", "none"]),
    ("translate", &["none"]),
];

const STRICT_TOKEN_OPEN_PROPERTIES: &[&str] = &["transitionProperty"];

fn strict_token_keywords(
    property: &UtilityPropertyTypeData,
    shorthands: &BTreeMap<String, String>,
) -> Option<(&'static [&'static str], bool)> {
    let target = shorthands
        .get(&property.name)
        .unwrap_or(&property.name)
        .as_str();
    if property.css_property.as_deref().unwrap_or(target) != target {
        return None;
    }
    let keywords = STRICT_TOKEN_KEYWORDS
        .iter()
        .find(|(name, _)| *name == target)
        .map(|(_, keywords)| *keywords)?;
    Some((keywords, STRICT_TOKEN_OPEN_PROPERTIES.contains(&target)))
}

fn utility_system_property_type(
    property: &UtilityPropertyTypeData,
    shorthands: &BTreeMap<String, String>,
    options: pandacss_config::TypegenOptions,
) -> String {
    let alias = property.alias.as_str();
    if options.strict_tokens {
        return match strict_token_keywords(property, shorthands) {
            Some((keywords, open)) => format!(
                "{alias} | WithEscapeHatch<{}>{}",
                data_type::literals_union(keywords),
                if open { " | AnyString" } else { "" }
            ),
            None => alias.to_owned(),
        };
    }

    if property.token_category.is_some() {
        return match utility_css_fallback_type(property) {
            Some(fallback) => render_ts_union([alias.to_owned(), fallback]),
            None => alias.to_owned(),
        };
    }

    if !options.strict_property_values && is_native_strict_mirror(property) {
        let css_property = property
            .css_property
            .as_deref()
            .unwrap_or(property.name.as_str());
        if let Some(entry) = strict_props::property_value_entry(css_property) {
            return css_property_member_value(entry);
        }
    }

    let css_property = property
        .css_property
        .as_deref()
        .unwrap_or(property.name.as_str());

    // Default-mode aliases already union native CSS shapes for strict_props keys.
    if strict_props::property_value_entry(css_property).is_some() {
        return alias.to_owned();
    }

    render_ts_union([alias.to_owned(), "CssAny".into()])
}

/// v1 `cssFallback` — unions the native `PropertyValueMap` entry for a known CSS property.
fn utility_css_fallback_type(property: &UtilityPropertyTypeData) -> Option<String> {
    let css_property = property
        .css_property
        .as_deref()
        .unwrap_or(property.name.as_str());

    if !pandacss_shared::css_properties::is_css_property(css_property) {
        return None;
    }

    Some(css_property_value_ref(css_property))
}

/// True when the utility has no tokens, literals, or custom values, so it can
/// mirror `SystemProperties`' native `PropertyValueMap` entry directly.
fn is_native_strict_mirror(property: &UtilityPropertyTypeData) -> bool {
    if property.token_category.is_some()
        || !property.literals.is_empty()
        || property.primitive.is_some()
    {
        return false;
    }

    let css_property = property
        .css_property
        .as_deref()
        .unwrap_or(property.name.as_str());
    if css_property != property.name {
        return false;
    }
    strict_props::property_value_entry(css_property).is_some()
}

fn needed_utility_aliases(
    data: &UtilityTypeData,
    options: pandacss_config::TypegenOptions,
) -> HashSet<String> {
    let mut needed = HashSet::new();
    for property in data.properties.values() {
        if options.strict_tokens
            || options.strict_property_values
            || property.token_category.is_some()
            || !is_native_strict_mirror(property)
        {
            needed.insert(property.alias.clone());
        }
    }
    needed
}

fn format_property_member(name: &str, value_type: &str) -> String {
    format!(
        "  {}?: ConditionalValue<{}>",
        quote_member(name),
        value_type
    )
}

fn build_system_properties_members(
    data: &UtilityTypeData,
    options: pandacss_config::TypegenOptions,
) -> String {
    let mut overrides: BTreeMap<&str, String> = BTreeMap::new();

    for property in data.properties.values() {
        if matches!(property.name.as_str(), "container" | "containerName") {
            continue;
        }
        if options.strict_tokens
            || options.strict_property_values
            || !is_native_strict_mirror(property)
        {
            overrides.insert(
                property.name.as_str(),
                utility_system_property_type(property, &data.shorthands, options),
            );
        }
    }

    overrides.insert("container", "CssContainer".into());
    overrides.insert("containerName", "ContainerName".into());

    if options.strict_property_values || options.strict_tokens {
        let covered = data
            .properties
            .values()
            .map(|property| property.css_property.as_deref().unwrap_or(&property.name))
            .collect::<BTreeSet<_>>();

        for entry in strict_props::PROPERTY_VALUES
            .iter()
            .filter(|entry| !covered.contains(entry.name))
            .filter(|entry| should_strict_narrow_native_property(entry.name, entry, options))
        {
            overrides.insert(entry.name, strict_property_value_type(entry, &[], None));
        }
    }

    let mut members = pandacss_shared::css_properties::CSS_PROPERTY_NAMES
        .iter()
        .map(|&name| {
            let value_type = overrides
                .remove(name)
                .unwrap_or_else(|| native_css_property_value_type(name, options));
            format_property_member(name, &value_type)
        })
        .collect::<Vec<_>>();

    for (name, value_type) in overrides {
        members.push(format_property_member(name, &value_type));
    }

    members.join("\n")
}

fn render_ts_union(parts: impl IntoIterator<Item = String>) -> String {
    let mut rendered = Vec::new();
    for part in parts {
        for atom in part.split(" | ") {
            if atom.is_empty() {
                continue;
            }
            let atom = atom.to_owned();
            if !rendered.contains(&atom) {
                rendered.push(atom);
            }
        }
    }

    if rendered.iter().any(|part| {
        matches!(
            part.as_str(),
            "CssColorGlobals" | "CssDimensionGlobals" | "CssAutoGlobals"
        )
    }) {
        rendered.retain(|part| part != "CssGlobals");
    }

    if rendered.iter().any(|part| part == "number") {
        rendered.retain(|part| part != "AnyNumber");
    }

    rendered.join(" | ")
}

/// Shared CSS value aliases and `PropertyValueMap` sourced from csstype `DataType.*`.
fn css_datatype_type_parts() -> Vec<String> {
    vec![
        r#"export type CssGlobals = "inherit" | "initial" | "revert" | "revert-layer" | "unset""#.into(),
        r#"export type CssColorGlobals = CssGlobals | "currentColor" | "transparent""#.into(),
        r#"export type CssDimensionGlobals = CssGlobals | "auto" | "fit-content" | "max-content" | "min-content""#.into(),
        r#"export type CssAutoGlobals = CssGlobals | "auto""#.into(),
        "export type CssLength = CssDimensionGlobals | (string & {}) | number".into(),
        format!(
            "export type CssNamedColor = {}",
            data_type::literals_union(data_type::NAMED_COLORS)
        ),
        format!(
            "export type CssSystemColor = {}",
            data_type::literals_union(data_type::SYSTEM_COLORS)
        ),
        "export type CssColor = CssColorGlobals | CssNamedColor | CssSystemColor | (string & {})".into(),
        format!(
            "export type CssAbsoluteSize = {}",
            data_type::literals_union(data_type::ABSOLUTE_SIZES)
        ),
        format!(
            "export type CssBgSize = CssLength | {}",
            data_type::literals_union(data_type::BG_SIZE_KEYWORDS)
        ),
        "export type CssFontSize = CssLength | CssAbsoluteSize | \"larger\" | \"smaller\" | \"math\"".into(),
        format!(
            "export type CssFontWeight = CssGlobals | {} | (string & {{}}) | number",
            data_type::literals_union(data_type::FONT_WEIGHT_KEYWORDS)
        ),
        format!(
            "export type CssLineWidth = CssLength | {}",
            data_type::literals_union(data_type::LINE_WIDTH_KEYWORDS)
        ),
        format!(
            "export type CssLineStyle = CssGlobals | {}",
            data_type::literals_union(data_type::LINE_STYLE_KEYWORDS)
        ),
        "export type CssLineStyleOpen = CssLineStyle | (string & {})".into(),
        format!(
            "export type CssRepeatStyle = CssGlobals | {} | (string & {{}})",
            data_type::literals_union(data_type::REPEAT_STYLE_KEYWORDS)
        ),
        format!(
            "export type CssFontStretch = CssGlobals | {} | (string & {{}})",
            data_type::literals_union(data_type::FONT_STRETCH_KEYWORDS)
        ),
        format!(
            "export type CssOverflow = CssGlobals | {}",
            data_type::literals_union(data_type::OVERFLOW_KEYWORDS)
        ),
        "export type CssOverflowOpen = CssOverflow | (string & {})".into(),
        format!(
            "export type CssOverflowShort = CssGlobals | {}",
            data_type::literals_union(data_type::OVERFLOW_SHORT_KEYWORDS)
        ),
        format!(
            "export type CssOverscrollBehavior = CssGlobals | {}",
            data_type::literals_union(data_type::OVERSCROLL_BEHAVIOR_KEYWORDS)
        ),
        "export type CssOverscrollBehaviorOpen = CssOverscrollBehavior | (string & {})"
            .into(),
        format!(
            "export type CssPosition = CssLength | {}",
            data_type::literals_union(data_type::POSITION_KEYWORDS)
        ),
        format!(
            "export type CssGenericFamily = {}",
            data_type::literals_union(data_type::GENERIC_FAMILIES)
        ),
        "export type CssFontFamily = CssGlobals | CssGenericFamily | (string & {})".into(),
        "export type CssNumeric = CssGlobals | (string & {}) | number".into(),
        "export type CssZIndex = CssAutoGlobals | (string & {}) | number".into(),
        "export type CssAny = CssGlobals | (string & {}) | number".into(),
        property_value_map_declaration(),
    ]
}

/// `SystemProperties`, selectors, `SystemStyleObject`, globals, and keyframe/fontface
/// shapes — all in one file so there's no cross-module boundary on the hot path.
fn system_module(
    conditions: &ConditionTypeData,
    data: &UtilityTypeData,
    keyframes: &[String],
    options: pandacss_config::TypegenOptions,
) -> Module {
    let jsx_style_props = options.jsx_style_props;
    let system_members = build_system_properties_members(data, options);

    let mut parts: Vec<String> = vec![
        "export type Pretty<T> = { [K in keyof T]: T[K] } & {}".into(),
        "export type DistributiveOmit<T, K extends keyof any> = T extends unknown ? Omit<T, K> : never".into(),
        "export type DistributiveUnion<T, U> = {\n  [K in keyof T]: K extends keyof U ? U[K] | T[K] : T[K]\n} & DistributiveOmit<U, keyof T>".into(),
        "export type Assign<T, U> = {\n  [K in keyof T]: K extends keyof U ? U[K] : T[K]\n} & U".into(),
    ];
    parts.extend(condition_type_parts(conditions, options));
    parts.extend(value_alias_parts(data, keyframes, options));
    parts.extend(vec![
        r#"export type AtRuleType = "media" | "layer" | "container" | "supports" | "page" | "scope" | "starting-style""#.into(),
        "export type Selector = `${string}&` | `&${string}` | `@${AtRuleType}${string}`".into(),
        "export type AnySelector = Selector | string".into(),
    ]);
    parts.extend(css_datatype_type_parts());
    parts.extend(vec![
        format!("interface LocalSystemProperties {{\n{system_members}\n}}"),
        "export interface SystemProperties extends Registered<\"SystemProperties\", LocalSystemProperties> {}".into(),
        "export type CssVarValue = ConditionalValue<CssVars | AnyString | AnyNumber>".into(),
        "export type CssVarProperties = {\n  [K in `--${string}`]?: CssVarValue\n}".into(),
        "export type NestedStyles = {\n  [K in Selector | Condition]?: SystemStyleObject\n}".into(),
        "export interface SystemStyleObject extends SystemProperties, CssVarProperties, NestedStyles {}".into(),
        "export type SystemStyleObjectWith<K extends keyof SystemProperties> = Pick<SystemProperties, K> & {\n  [S in Selector | Condition]?: SystemStyleObjectWith<K>\n}".into(),
        "export type SystemStyleObjectWithout<K extends keyof SystemProperties> = SystemStyleObjectWith<Exclude<keyof SystemProperties, K>>".into(),
        "export interface GlobalStyleObject {\n  [selector: string]: SystemStyleObject\n}".into(),
        "export interface CssKeyframes {\n  [name: string]: {\n    [time: string]: SystemStyleObject\n  }\n}".into(),
        r#"export interface GlobalFontfaceRule {
  fontFamily: string
  src: string
  fontStyle?: string
  fontWeight?: string | number
  fontDisplay?: "auto" | "block" | "swap" | "fallback" | "optional"
  unicodeRange?: string
  fontFeatureSettings?: string
  fontVariationSettings?: string
  fontStretch?: string
  ascentOverride?: string
  descentOverride?: string
  lineGapOverride?: string
  sizeAdjust?: string
}

export type FontfaceRule = Omit<GlobalFontfaceRule, "fontFamily">

export interface GlobalFontface {
  [name: string]: FontfaceRule | FontfaceRule[]
}"#
        .into(),
    ]);
    parts.extend(jsx_style_type_parts(jsx_style_props));

    Module::new()
        .with_import(ImportDecl::ty(["Registered"], "./register"))
        .with_import(ImportDecl::ty(["TokenValue"], "./tokens"))
        .with_item(type_raw(parts.join("\n\n")))
}

fn property_value_map_declaration() -> String {
    let mut canonical_keywords: BTreeMap<(String, bool), &str> = BTreeMap::new();
    let members = strict_props::PROPERTY_VALUES
        .iter()
        .map(|entry| {
            format!(
                "  {}: {}",
                quote_member(entry.name),
                property_value_map_member_type(entry, &mut canonical_keywords)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("export type PropertyValueMap = {{\n{members}\n}}")
}

fn keywords_signature(keywords: &[&str], open: bool) -> (String, bool) {
    (keywords.join("\0"), open)
}

fn property_value_map_member_type(
    entry: &strict_props::PropertyValueEntry,
    canonical_keywords: &mut BTreeMap<(String, bool), &str>,
) -> String {
    if let strict_props::PropertyValueKind::Keywords { keywords, open } = entry.kind {
        let signature = keywords_signature(keywords, open);
        if let Some(canonical) = canonical_keywords.get(&signature) {
            return format!("PropertyValueMap[{}]", string_literal(canonical));
        }
        canonical_keywords.insert(signature, entry.name);
    }

    property_value_raw_type(entry)
}

fn property_value_raw_type(entry: &strict_props::PropertyValueEntry) -> String {
    match entry.kind {
        strict_props::PropertyValueKind::Keywords { keywords, open } => {
            keywords_value_type(keywords, open)
        }
        strict_props::PropertyValueKind::Length => "CssLength".into(),
        strict_props::PropertyValueKind::Color => "CssColor".into(),
        strict_props::PropertyValueKind::Numeric => "CssNumeric".into(),
        strict_props::PropertyValueKind::ZIndex => "CssZIndex".into(),
        strict_props::PropertyValueKind::BgSize => "CssBgSize".into(),
        strict_props::PropertyValueKind::FontSize => "CssFontSize".into(),
        strict_props::PropertyValueKind::FontWeight => "CssFontWeight".into(),
        strict_props::PropertyValueKind::LineWidth => "CssLineWidth".into(),
        strict_props::PropertyValueKind::Position => "CssPosition".into(),
        strict_props::PropertyValueKind::FontFamily => "CssFontFamily".into(),
        strict_props::PropertyValueKind::LineStyle { open } => {
            if open {
                "CssLineStyleOpen".into()
            } else {
                "CssLineStyle".into()
            }
        }
        strict_props::PropertyValueKind::RepeatStyle => "CssRepeatStyle".into(),
        strict_props::PropertyValueKind::FontStretch => "CssFontStretch".into(),
        strict_props::PropertyValueKind::Overflow { open } => {
            if open {
                "CssOverflowOpen".into()
            } else {
                "CssOverflow".into()
            }
        }
        strict_props::PropertyValueKind::OverflowShort => "CssOverflowShort".into(),
        strict_props::PropertyValueKind::OverscrollBehavior { open } => {
            if open {
                "CssOverscrollBehaviorOpen".into()
            } else {
                "CssOverscrollBehavior".into()
            }
        }
    }
}

fn keywords_value_type(keywords: &[&str], open: bool) -> String {
    if keywords.is_empty() {
        return "CssGlobals".into();
    }

    let rendered = keywords
        .iter()
        .map(|keyword| string_literal(keyword))
        .collect::<Vec<_>>()
        .join(" | ");

    if open {
        format!("CssGlobals | {rendered} | (string & {{}})")
    } else {
        format!("CssGlobals | {rendered}")
    }
}

fn css_property_member_value(entry: &strict_props::PropertyValueEntry) -> String {
    let inner = css_property_value_ref(entry.name);
    if native_css_property_needs_any_string(entry) {
        format!("{inner} | AnyString")
    } else {
        inner
    }
}

fn css_property_value_ref(property: &str) -> String {
    if strict_props::property_value_entry(property).is_some() {
        format!("PropertyValueMap[{}]", string_literal(property))
    } else {
        "CssAny".into()
    }
}

fn jsx_style_type_parts(mode: JsxStylePropsConfig) -> Vec<String> {
    let jsx_style_props = match mode {
        JsxStylePropsConfig::All => "SystemStyleObject & WithCss",
        JsxStylePropsConfig::Minimal => "WithCss",
        JsxStylePropsConfig::None => "{}",
    };
    let html_props = match mode {
        JsxStylePropsConfig::All => {
            "export type JsxHTMLProps<T extends Record<string, any>, P extends Record<string, any> = {}> = Assign<WithHTMLProps<T>, P>"
        }
        JsxStylePropsConfig::Minimal | JsxStylePropsConfig::None => {
            "export type JsxHTMLProps<T extends Record<string, any>, P extends Record<string, any> = {}> = Omit<T, keyof P> & P"
        }
    };

    vec![format!(
        r#"type CssProp = SystemStyleObject | undefined | null | false | CssProp[]

interface WithCss {{
  css?: CssProp
}}

export type JsxStyleProps = {jsx_style_props}

export interface PatchedHTMLProps {{
  htmlWidth?: string | number
  htmlHeight?: string | number
  htmlTranslate?: "yes" | "no" | undefined
  htmlContent?: string
}}

export type OmittedHTMLProps = "color" | "translate" | "transition" | "width" | "height" | "content"

type WithHTMLProps<T> = DistributiveOmit<T, OmittedHTMLProps> & PatchedHTMLProps

{html_props}"#
    )]
}

fn index_module(ctx: CodegenContext<'_>) -> Module {
    let mut sources = vec![
        "./register",
        "./tokens",
        "./system",
        "./pattern",
        "./recipe",
    ];
    // Mirrors the jsx artifact's own framework gate.
    if ctx
        .config
        .jsx_framework
        .as_ref()
        .is_some_and(JsxFramework::is_known)
    {
        sources.push("./jsx");
    }

    sources.into_iter().fold(Module::new(), |module, source| {
        module.with_item(Item::ty(ItemNode::Export(ExportDecl::TypeStar {
            source: source.into(),
        })))
    })
}

fn value_alias_type(
    parts: &[ValueTypePart],
    options: pandacss_config::TypegenOptions,
    strict_entry: Option<&'static strict_props::PropertyValueEntry>,
) -> String {
    let mapped_css_property = mapped_css_property_from_parts(parts);
    let token_backed = has_token_part(parts);

    // Strictness lives in the alias, computed once per category, not wrapped
    // per property — so tsc instantiates each strict wrapper once, not per property.
    if options.strict_tokens && token_backed {
        let strict_parts = parts
            .iter()
            .filter(|part| {
                matches!(
                    part,
                    ValueTypePart::TokenCategory(_)
                        | ValueTypePart::Literal(_)
                        | ValueTypePart::CssVars
                )
            })
            .map(value_part)
            .collect::<Vec<_>>();

        let strict_type = if strict_parts.is_empty() {
            "CssVars".into()
        } else {
            strict_parts.join(" | ")
        };

        // CSS-wide keywords (`auto`, `currentColor`, …) stay assignable under
        // strictTokens — there's no token to substitute, so no design-drift risk.
        let globals = strict_token_globals(parts);
        return format!("WithEscapeHatch<{globals} | {strict_type}>");
    }

    // v1 `strictPropertyList` props narrow to their CSS keyword union (configured
    // utility values win over the csstype table). Mirror v1: strictTokens also
    // narrows these when the csstype union is closed, e.g. `position`.
    if let Some(entry) = strict_entry
        && entry.is_keywords()
        && should_strict_narrow_native_property(entry.name, entry, options)
    {
        let literals = parts
            .iter()
            .filter(|part| matches!(part, ValueTypePart::Literal(_)))
            .map(value_part)
            .collect::<Vec<_>>();
        let css_property = mapped_css_property.filter(|_| !options.strict_tokens);
        return strict_property_value_type(entry, &literals, css_property);
    }

    if let Some(entry) = strict_entry
        && is_native_mirror_parts(parts)
    {
        return native_css_property_value_type(entry.name, options);
    }

    // strictTokens: a utility with configured values is strict even without a
    // token category — v1 dropped the freeform fallback for any utility with a
    // values map. A freeform `string` primitive makes the wrap a no-op.
    let freeform = parts
        .iter()
        .any(|part| matches!(part, ValueTypePart::Primitive(PrimitiveType::String)));
    if options.strict_tokens && !freeform {
        let strict_parts = parts
            .iter()
            .filter(|part| {
                !matches!(
                    part,
                    ValueTypePart::AnyString
                        | ValueTypePart::AnyNumber
                        | ValueTypePart::CssProperty(_)
                )
            })
            .map(value_part)
            .collect::<Vec<_>>();

        if !strict_parts.is_empty() {
            return format!("WithEscapeHatch<CssGlobals | {}>", strict_parts.join(" | "));
        }
    }

    if let Some(entry) = strict_entry
        && !options.strict_tokens
        && !options.strict_property_values
    {
        return default_utility_alias_with_native(parts, entry);
    }

    value_parts_union(parts, options.strict_tokens)
}

fn default_utility_alias_with_native(
    parts: &[ValueTypePart],
    entry: &strict_props::PropertyValueEntry,
) -> String {
    let native = css_property_value_ref(entry.name);
    let mut rendered: Vec<String> = parts
        .iter()
        .filter(|part| {
            !matches!(
                part,
                ValueTypePart::Primitive(_)
                    | ValueTypePart::CssProperty(_)
                    | ValueTypePart::AnyString
            )
        })
        .map(value_part)
        .collect();
    rendered.push(native);

    if native_css_property_needs_any_string(entry) {
        rendered.push("AnyString".into());
    }
    if !rendered.iter().any(|part| part == "CssVars") {
        rendered.push("CssVars".into());
    }
    if !rendered
        .iter()
        .any(|part| part == "AnyNumber" || part == "number")
    {
        rendered.push("AnyNumber".into());
    }

    render_ts_union(rendered)
}

fn native_css_property_needs_any_string(entry: &strict_props::PropertyValueEntry) -> bool {
    matches!(
        entry.kind,
        strict_props::PropertyValueKind::Keywords { open: false, .. }
            | strict_props::PropertyValueKind::LineStyle { open: false }
            | strict_props::PropertyValueKind::Overflow { open: false }
            | strict_props::PropertyValueKind::OverflowShort
            | strict_props::PropertyValueKind::OverscrollBehavior { open: false }
    )
}

fn is_native_mirror_parts(parts: &[ValueTypePart]) -> bool {
    let mut has_string = false;
    let mut has_number = false;
    for part in parts {
        match part {
            ValueTypePart::Primitive(PrimitiveType::String) => has_string = true,
            ValueTypePart::Primitive(PrimitiveType::Number) => has_number = true,
            ValueTypePart::CssVars | ValueTypePart::AnyString => {}
            _ => return false,
        }
    }

    has_string && has_number
}

fn mapped_css_property_from_parts(parts: &[ValueTypePart]) -> Option<&str> {
    parts.iter().find_map(|part| {
        if let ValueTypePart::CssProperty(property) = part {
            Some(property.as_str())
        } else {
            None
        }
    })
}

fn strict_property_value_type(
    entry: &strict_props::PropertyValueEntry,
    literals: &[String],
    mapped_css_property: Option<&str>,
) -> String {
    // Open keyword props keep `(string & {})` in default mode; strict narrowing
    // emits a closed keyword union instead of indexing `PropertyValueMap`.
    if literals.is_empty()
        && mapped_css_property.is_none()
        && let strict_props::PropertyValueKind::Keywords {
            keywords,
            open: true,
            ..
        } = entry.kind
    {
        return strict_keywords_type(keywords, &[], None);
    }

    if literals.is_empty() && mapped_css_property.is_none() && entry.is_keywords() {
        return format!("WithEscapeHatch<{}>", css_property_value_ref(entry.name));
    }

    match entry.kind {
        strict_props::PropertyValueKind::Keywords { keywords, .. } => {
            strict_keywords_type(keywords, literals, mapped_css_property)
        }
        strict_props::PropertyValueKind::Length => "WithEscapeHatch<CssLength>".into(),
        strict_props::PropertyValueKind::Color => "WithEscapeHatch<CssColor>".into(),
        strict_props::PropertyValueKind::Numeric => "WithEscapeHatch<CssNumeric>".into(),
        strict_props::PropertyValueKind::ZIndex => "WithEscapeHatch<CssZIndex>".into(),
        strict_props::PropertyValueKind::BgSize => "WithEscapeHatch<CssBgSize>".into(),
        strict_props::PropertyValueKind::FontSize => "WithEscapeHatch<CssFontSize>".into(),
        strict_props::PropertyValueKind::FontWeight => "WithEscapeHatch<CssFontWeight>".into(),
        strict_props::PropertyValueKind::LineWidth => "WithEscapeHatch<CssLineWidth>".into(),
        strict_props::PropertyValueKind::Position => "WithEscapeHatch<CssPosition>".into(),
        strict_props::PropertyValueKind::FontFamily => "WithEscapeHatch<CssFontFamily>".into(),
        strict_props::PropertyValueKind::LineStyle { .. } => strict_keywords_type(
            data_type::LINE_STYLE_KEYWORDS,
            literals,
            mapped_css_property,
        ),
        strict_props::PropertyValueKind::RepeatStyle => strict_keywords_type(
            data_type::REPEAT_STYLE_KEYWORDS,
            literals,
            mapped_css_property,
        ),
        strict_props::PropertyValueKind::FontStretch => strict_keywords_type(
            data_type::FONT_STRETCH_KEYWORDS,
            literals,
            mapped_css_property,
        ),
        strict_props::PropertyValueKind::Overflow { .. } => {
            strict_keywords_type(data_type::OVERFLOW_KEYWORDS, literals, mapped_css_property)
        }
        strict_props::PropertyValueKind::OverflowShort => strict_keywords_type(
            data_type::OVERFLOW_SHORT_KEYWORDS,
            literals,
            mapped_css_property,
        ),
        strict_props::PropertyValueKind::OverscrollBehavior { .. } => strict_keywords_type(
            data_type::OVERSCROLL_BEHAVIOR_KEYWORDS,
            literals,
            mapped_css_property,
        ),
    }
}

fn strict_keywords_type(
    keywords: &[&str],
    literals: &[String],
    mapped_css_property: Option<&str>,
) -> String {
    let mut rendered = if literals.is_empty() {
        keywords
            .iter()
            .map(|keyword| string_literal(keyword))
            .collect::<Vec<_>>()
    } else {
        literals.to_vec()
    };

    if let Some(property) = mapped_css_property {
        rendered.push(css_property_value_ref(property));
    }

    if rendered.is_empty() {
        return "WithEscapeHatch<CssGlobals | CssVars>".into();
    }

    format!(
        "WithEscapeHatch<CssGlobals | CssVars | OnlyKnown<{}>>",
        rendered.join(" | ")
    )
}

fn value_parts_union(parts: &[ValueTypePart], strict_tokens: bool) -> String {
    // Only unions the mapped CSS property's raw type when the utility declares
    // an explicit `property` field and `strictTokens` is off.
    let mut rendered = parts
        .iter()
        .filter(|part| !(strict_tokens && matches!(part, ValueTypePart::CssProperty(_))))
        .map(value_part)
        .collect::<Vec<_>>();

    if rendered.is_empty() {
        return "unknown".into();
    }

    // Mirror strictTokens: token utilities accept category globals in default mode too.
    if !strict_tokens && has_token_part(parts) {
        rendered.insert(0, strict_token_globals(parts));
    }

    if !rendered
        .iter()
        .any(|part| part == "AnyNumber" || part == "number")
    {
        rendered.push("AnyNumber".into());
    }

    render_ts_union(rendered)
}

fn has_token_part(parts: &[ValueTypePart]) -> bool {
    parts
        .iter()
        .any(|part| matches!(part, ValueTypePart::TokenCategory(_)))
}

/// The CSS-wide keywords plus the non-tokenizable keywords `category`'s
/// properties accept (per csstype). No extras falls back to bare `CssGlobals`.
fn category_globals(category: &str) -> &'static str {
    match category {
        "colors" => "CssColorGlobals",
        "sizes" => "CssDimensionGlobals",
        "spacing" | "zIndex" | "aspectRatios" => "CssAutoGlobals",
        _ => "CssGlobals",
    }
}

fn strict_token_globals(parts: &[ValueTypePart]) -> String {
    let mut names: Vec<&str> = parts
        .iter()
        .filter_map(|part| match part {
            ValueTypePart::TokenCategory(category) => Some(category_globals(category)),
            _ => None,
        })
        .collect();
    names.sort_unstable();
    names.dedup();

    // Every category alias already includes `CssGlobals` — drop the bare one once a richer alias is present.
    if names.len() > 1 {
        names.retain(|name| *name != "CssGlobals");
    }

    if names.is_empty() {
        "CssGlobals".to_owned()
    } else {
        names.join(" | ")
    }
}

fn value_part(part: &ValueTypePart) -> String {
    match part {
        ValueTypePart::TokenCategory(category) => {
            format!("TokenValue<{}>", string_literal(category))
        }
        ValueTypePart::CssProperty(property) => css_property_value_ref(property),
        ValueTypePart::Literal(value) => string_literal(value),
        ValueTypePart::Primitive(primitive) => match primitive {
            pandacss_config::PrimitiveType::String => "string".into(),
            pandacss_config::PrimitiveType::Number => "number".into(),
            pandacss_config::PrimitiveType::Boolean => "boolean".into(),
        },
        ValueTypePart::CssVars => "CssVars".into(),
        ValueTypePart::AnyString => "AnyString".into(),
        ValueTypePart::AnyNumber => "AnyNumber".into(),
    }
}

pub(crate) fn pattern_property_type(kind: &PatternPropertyTypeKind) -> String {
    match kind {
        PatternPropertyTypeKind::Enum { values } => {
            format!("ConditionalValue<{}>", string_union(values, "string"))
        }
        PatternPropertyTypeKind::Token { category, property } => {
            let token = format!("TokenValue<{}>", string_literal(category));
            property.as_ref().map_or_else(
                || format!("ConditionalValue<{token}>"),
                |property| {
                    format!(
                        "ConditionalValue<{token} | SystemProperties[{}]>",
                        string_literal(property)
                    )
                },
            )
        }
        PatternPropertyTypeKind::Property { property } => {
            format!("SystemProperties[{}]", string_literal(property))
        }
        PatternPropertyTypeKind::Primitive { primitive } => {
            let primitive = match primitive {
                pandacss_config::PrimitiveType::String => "string",
                pandacss_config::PrimitiveType::Number => "number",
                pandacss_config::PrimitiveType::Boolean => "boolean",
            };
            format!("ConditionalValue<{primitive}>")
        }
        PatternPropertyTypeKind::Unknown => "ConditionalValue<unknown>".into(),
    }
}
