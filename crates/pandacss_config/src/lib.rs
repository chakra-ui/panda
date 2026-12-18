//! Serialized configuration types consumed by the Panda Rust runtime.

// === Module Declarations ===

mod ranges;
mod theme;
mod type_data;
mod validate;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

// === Exported Types ===

pub use theme::{
    Asset, AssetType, AssetValue, Border, BorderStyle, BorderValue, ColorPaletteOptions,
    CompoundVariantConfig, ContainerCondition, Deprecated, EasingValue, FontValue, Gradient,
    GradientStop, GradientStops, GradientValue, RecipeConfig, SemanticTokens, SemanticValue,
    Shadow, ShadowValue, StringOrNumber, StyleConfig, Theme, ThemeVariant, ThemeVariantsMap,
    TokenEntry, TokenGroup, TokenNode, Tokens, VariantSelection,
};
pub use type_data::{
    ConditionTypeData, PatternPropertyTypeData, PatternPropertyTypeKind, PatternTypeData,
    PatternTypeDefinition, PrimitiveType, RESERVED_VALUE_ALIAS_NAMES, RecipeTypeData,
    RecipeTypeDefinition, SelectorTypeData, SlotRecipeTypeDefinition, Spec, TokenCategoryTypeData,
    TokenTypeData, TypeData, TypegenOptions, UtilityPropertyTypeData, UtilityTypeData,
    ValueAliasTypeData, ValueTypePart, VariantTypeData, VariantTypeMap, token_category_type_name,
    value_alias_name,
};
pub use validate::{
    convert_array_conditions, validate_config, validate_config_value, validation_mode_from_value,
};

// === Type Aliases ===

pub type Conditions = BTreeMap<String, ConditionQuery>;
pub type PatternMap = BTreeMap<String, PatternConfig>;
pub type UtilityMap = BTreeMap<String, UtilityConfig>;

// === Default Constants ===

pub const DEFAULT_OUTDIR: &str = "styled-system";
pub const DEFAULT_JSX_FACTORY: &str = "styled";
pub const DEFAULT_SEPARATOR: &str = "_";
pub const DEFAULT_CSS_VAR_ROOT: &str = ":where(:root, :host)";
pub const DEFAULT_JSX_COMPONENT_NAMES: &[&str] = &["Box"];
pub const DEFAULT_PATTERN_JSX_ELEMENT: &str = "div";

// === Helper Default Functions ===

fn default_outdir() -> String {
    DEFAULT_OUTDIR.to_owned()
}

fn default_jsx_factory() -> String {
    DEFAULT_JSX_FACTORY.to_owned()
}

fn default_separator() -> String {
    DEFAULT_SEPARATOR.to_owned()
}

fn default_true() -> bool {
    true
}

// === Core Config Type ===

/// JSON-safe resolved config snapshot from the JS side. JS still executes
/// `panda.config.*`, resolves presets, and runs config-phase plugins; Rust
/// gets this shape after runtime-only hooks/plugins are stripped.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Serialized user config mirrors JavaScript options where booleans are independent flags"
)]
pub struct UserConfig {
    #[serde(default)]
    pub cwd: String,
    #[serde(default = "default_outdir")]
    pub outdir: String,
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub import_map: Option<ImportMap>,
    /// Package specifier of the design system this project consumes directly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design_system: Option<String>,
    #[serde(default)]
    pub jsx_framework: Option<JsxFramework>,
    #[serde(default = "default_jsx_factory")]
    pub jsx_factory: String,
    #[serde(default)]
    pub jsx_style_props: Option<JsxStylePropsConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jsx_match_tag: Vec<JsxMatchTagRule>,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub conditions: Conditions,
    #[serde(default)]
    pub utilities: UtilityMap,
    /// Variable name -> the utility that registered it, hoisted from utility `globalVars`.
    /// Lets the emitter tell a real collision from a merely reserved name.
    #[serde(default, rename = "utilityGlobalVars")]
    pub utility_global_vars: BTreeMap<String, String>,
    #[serde(default)]
    pub patterns: PatternMap,
    #[serde(default)]
    pub prefix: PrefixConfig,
    #[serde(default)]
    pub hash: HashConfig,
    #[serde(default = "default_true")]
    pub shorthands: bool,
    #[serde(default = "default_separator")]
    pub separator: String,
    #[serde(default)]
    pub static_css: Value,
    #[serde(default)]
    pub global_css: Value,
    #[serde(default)]
    pub global_vars: Value,
    #[serde(default = "default_css_var_root")]
    pub css_var_root: String,
    #[serde(default)]
    pub global_fontface: Value,
    #[serde(default)]
    pub themes: ThemeVariantsMap,
    #[serde(default)]
    pub layers: CascadeLayers,
    #[serde(default)]
    pub preflight: PreflightConfig,
    #[serde(default, deserialize_with = "deserialize_optimize_config")]
    pub optimize: OptimizeConfig,
    #[serde(default)]
    pub out_extension: CodegenFormat,
    #[serde(default)]
    pub force_import_extension: bool,
    #[serde(default, rename = "strictTokens")]
    pub strict_tokens: bool,
    #[serde(default, rename = "strictPropertyValues")]
    pub strict_property_values: bool,
    #[serde(default)]
    pub validation: ValidationMode,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

// === UserConfig Implementation ===

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            cwd: String::new(),
            outdir: default_outdir(),
            include: Vec::new(),
            exclude: Vec::new(),
            import_map: None,
            design_system: None,
            jsx_framework: None,
            jsx_factory: default_jsx_factory(),
            jsx_style_props: None,
            jsx_match_tag: Vec::new(),
            theme: Theme::default(),
            conditions: Conditions::default(),
            utilities: UtilityMap::default(),
            utility_global_vars: BTreeMap::default(),
            patterns: PatternMap::default(),
            prefix: PrefixConfig::default(),
            hash: HashConfig::default(),
            shorthands: true,
            separator: default_separator(),
            static_css: Value::default(),
            global_css: Value::default(),
            global_vars: Value::default(),
            css_var_root: default_css_var_root(),
            global_fontface: Value::default(),
            themes: ThemeVariantsMap::default(),
            layers: CascadeLayers::default(),
            preflight: PreflightConfig::default(),
            optimize: OptimizeConfig::default(),
            out_extension: CodegenFormat::default(),
            force_import_extension: false,
            strict_tokens: false,
            strict_property_values: false,
            validation: ValidationMode::default(),
            extra: serde_json::Map::new(),
        }
    }
}

fn default_css_var_root() -> String {
    DEFAULT_CSS_VAR_ROOT.to_owned()
}

fn deserialize_optimize_config<'de, D>(deserializer: D) -> Result<OptimizeConfig, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    if value.is_null() {
        return Ok(OptimizeConfig::default());
    }
    if value.is_object() {
        return serde_json::from_value(value).map_err(serde::de::Error::custom);
    }
    Ok(OptimizeConfig::default())
}

impl UserConfig {
    #[must_use]
    pub fn outdir(&self) -> &str {
        if self.outdir.is_empty() {
            DEFAULT_OUTDIR
        } else {
            &self.outdir
        }
    }

    /// `exclude` globs plus [`Self::outdir`], so generated artifacts aren't parsed as app source.
    #[must_use]
    pub fn scan_exclude(&self) -> Vec<String> {
        let mut exclude = self.exclude.clone();
        let outdir = self.outdir();
        if !exclude_covers_outdir(&exclude, outdir) {
            exclude.push(format!("{}/**", outdir.trim_end_matches('/')));
        }
        if !exclude.iter().any(|pattern| pattern == "**/*.d.ts") {
            exclude.push("**/*.d.ts".to_owned());
        }
        exclude
    }

    #[must_use]
    pub fn jsx_factory(&self) -> &str {
        if self.jsx_factory.is_empty() {
            DEFAULT_JSX_FACTORY
        } else {
            &self.jsx_factory
        }
    }

    #[must_use]
    pub fn separator(&self) -> &str {
        if self.separator.is_empty() {
            DEFAULT_SEPARATOR
        } else {
            &self.separator
        }
    }

    #[must_use]
    pub fn css_var_root(&self) -> &str {
        if self.css_var_root.is_empty() {
            DEFAULT_CSS_VAR_ROOT
        } else {
            &self.css_var_root
        }
    }

    #[must_use]
    pub fn condition_names(&self) -> Vec<String> {
        let mut names = BTreeSet::new();
        names.insert("base".to_owned());

        for key in self.conditions.keys().filter(|key| !key.is_empty()) {
            names.insert(format!("_{key}"));
        }

        for key in self.themes.keys().filter(|key| !key.is_empty()) {
            names.insert(theme_condition_name(key));
        }

        names.extend(self.theme.breakpoint_condition_keys().map(str::to_owned));
        names.extend(self.theme.container_condition_keys().map(str::to_owned));
        names.into_iter().collect()
    }

    #[must_use]
    pub fn breakpoint_condition(&self, condition: &str) -> Option<String> {
        self.theme.breakpoint_condition_query(condition)
    }

    #[must_use]
    pub fn container_condition(&self, condition: &str) -> Option<String> {
        self.theme.container_condition_query(condition)
    }

    #[must_use]
    pub fn is_condition_key(&self, condition: &str) -> bool {
        condition == "base"
            || condition.starts_with('_')
            || condition.starts_with('@')
            || condition.contains('&')
            || self.breakpoint_condition(condition).is_some()
            || self.container_condition(condition).is_some()
    }

    #[must_use]
    pub fn theme_condition(&self, condition: &str) -> Option<String> {
        let key = self.theme_for_condition(condition)?;
        Some(format!(
            "&:where([data-panda-theme={key}], [data-panda-theme={key}] *)"
        ))
    }

    /// The theme a `_theme{Name}` condition refers to.
    #[must_use]
    pub fn theme_for_condition(&self, condition: &str) -> Option<&str> {
        let theme = condition.strip_prefix("_theme")?;
        self.themes
            .keys()
            .find(|key| capitalize_for_theme_condition(key) == theme)
            .map(String::as_str)
    }

    #[must_use]
    pub fn theme_root_selector(&self, theme: &str) -> Option<String> {
        self.themes
            .contains_key(theme)
            .then(|| format!("[data-panda-theme={theme}]"))
    }
}

pub fn static_css_rule_properties(rule: &Value) -> impl Iterator<Item = (&String, &Value)> {
    rule.get("properties")
        .unwrap_or(rule)
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(property, _)| {
            !matches!(
                property.as_str(),
                "properties" | "conditions" | "responsive" | "recipes" | "patterns"
            )
        })
}

#[must_use]
pub fn theme_condition_name(theme: &str) -> String {
    format!("_theme{}", capitalize_for_theme_condition(theme))
}

fn capitalize_for_theme_condition(value: &str) -> String {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::new();
    out.extend(first.to_uppercase());
    out.push_str(chars.as_str());
    out
}

/// Stylesheet optimization switches, opt-in since Panda normally emits the
/// complete token/keyframe surface for external CSS.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "opt-in flags are independent; no shared state machine"
)]
pub struct OptimizeConfig {
    #[serde(default)]
    pub remove_unused_tokens: bool,
    #[serde(default)]
    pub remove_unused_keyframes: bool,
    /// Default `false` emits every compound variant group on first recipe
    /// usage. `true` emits only groups matching statically-selected props
    /// (smaller CSS; pair with `staticCss.recipes`).
    #[serde(default)]
    pub smart_compound_variants: bool,
    /// When `true`, design-system build-info hydrate is narrowed to export
    /// names the consumer imports from that package (host-side; default off).
    #[serde(default)]
    pub treeshake_design_system: bool,
    /// Seed emitted `@property` registrations as plain declarations too, for engines
    /// that ignore `@property` (Safari < 16.4, Firefox < 128) and would otherwise drop
    /// any declaration reading an unregistered variable.
    #[serde(default)]
    pub property_fallback: bool,
}

/// User-facing names for the five cascade layers (matches v1's
/// `config.layers: Partial<CascadeLayers>`). The semantic identity
/// (`StylesheetLayer::*`) is fixed; only the emitted name changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CascadeLayers {
    #[serde(default = "CascadeLayers::default_reset")]
    pub reset: String,
    #[serde(default = "CascadeLayers::default_base")]
    pub base: String,
    #[serde(default = "CascadeLayers::default_tokens")]
    pub tokens: String,
    #[serde(default = "CascadeLayers::default_recipes")]
    pub recipes: String,
    #[serde(default = "CascadeLayers::default_utilities")]
    pub utilities: String,
}

impl Default for CascadeLayers {
    fn default() -> Self {
        Self {
            reset: Self::default_reset(),
            base: Self::default_base(),
            tokens: Self::default_tokens(),
            recipes: Self::default_recipes(),
            utilities: Self::default_utilities(),
        }
    }
}

impl CascadeLayers {
    fn default_reset() -> String {
        "reset".to_owned()
    }
    fn default_base() -> String {
        "base".to_owned()
    }
    fn default_tokens() -> String {
        "tokens".to_owned()
    }
    fn default_recipes() -> String {
        "recipes".to_owned()
    }
    fn default_utilities() -> String {
        "utilities".to_owned()
    }

    /// Fixed emit order as `(semantic_field_name, user_facing_name)` pairs —
    /// single source of truth for both emission and collision detection.
    #[must_use]
    pub fn ordered(&self) -> [(&'static str, &str); 5] {
        [
            ("reset", &self.reset),
            ("base", &self.base),
            ("tokens", &self.tokens),
            ("recipes", &self.recipes),
            ("utilities", &self.utilities),
        ]
    }

    /// Names for the public `@layer …;` preamble.
    #[must_use]
    pub fn declaration_names(&self) -> Vec<String> {
        vec![
            self.reset.clone(),
            self.base.clone(),
            self.tokens.clone(),
            self.recipes.clone(),
            self.utilities.clone(),
        ]
    }

    /// Internal recipe sub-layer order. Slot recipes sit after regular base but
    /// before regular variants and compounds.
    #[must_use]
    pub fn recipe_declaration_names(&self) -> Vec<String> {
        let recipes = &self.recipes;
        vec![
            format!("{recipes}.base"),
            format!("{recipes}.slots"),
            format!("{recipes}.variants"),
            format!("{recipes}.compound_variants"),
        ]
    }

    /// Internal slot recipe sub-layer order.
    #[must_use]
    pub fn slot_recipe_declaration_names(&self) -> Vec<String> {
        let recipes = &self.recipes;
        vec![
            format!("{recipes}.slots.base"),
            format!("{recipes}.slots.variants"),
            format!("{recipes}.slots.compound_variants"),
        ]
    }
}

/// Reset/preflight config; matches JS `true | false | { scope?, level? }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PreflightConfig {
    Bool(bool),
    Options(PreflightOptions),
}

impl Default for PreflightConfig {
    fn default() -> Self {
        Self::Bool(false)
    }
}

impl PreflightConfig {
    #[must_use]
    pub fn enabled(&self) -> bool {
        match self {
            Self::Bool(value) => *value,
            Self::Options(_) => true,
        }
    }

    #[must_use]
    pub fn options(&self) -> Option<&PreflightOptions> {
        match self {
            Self::Options(options) => Some(options),
            Self::Bool(_) => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<PreflightLevel>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreflightLevel {
    #[default]
    Parent,
    Element,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationMode {
    None,
    #[default]
    Warn,
    Error,
}

/// Output format for generated artifacts. `Ts` emits source `.ts` directly;
/// `Js`/`Mjs` split into a runtime file (`CommonJS`/ESM) plus a `.d.ts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodegenFormat {
    #[default]
    Js,
    Mjs,
    Ts,
}

impl CodegenFormat {
    #[must_use]
    pub fn is_source_ts(self) -> bool {
        matches!(self, Self::Ts)
    }

    #[must_use]
    pub fn is_split(self) -> bool {
        !self.is_source_ts()
    }

    #[must_use]
    pub fn runtime_extension(self) -> &'static str {
        match self {
            Self::Js => "js",
            Self::Mjs => "mjs",
            Self::Ts => "ts",
        }
    }

    /// Companion declaration extension for extensionless imports.
    ///
    /// `mjs` uses `.d.ts` so TypeScript bundler resolution can find
    /// `styled-system/css`. Pair `.mjs` with `.d.mts` via
    /// [`Self::explicit_declaration_extension`] when generated specifiers
    /// include file extensions.
    #[must_use]
    pub fn declaration_extension(self) -> Option<&'static str> {
        match self {
            Self::Js | Self::Mjs => Some("d.ts"),
            Self::Ts => None,
        }
    }

    /// Companion declaration extension when generated imports include extensions.
    ///
    /// Pairs `.mjs` with `.d.mts` for Deno / `NodeNext` consumers that opt into
    /// `forceImportExtension`.
    #[must_use]
    pub fn explicit_declaration_extension(self) -> Option<&'static str> {
        match self {
            Self::Js => Some("d.ts"),
            Self::Mjs => Some("d.mts"),
            Self::Ts => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMap {
    #[serde(default)]
    pub css: Vec<String>,
    #[serde(default, alias = "recipes")]
    pub recipe: Vec<String>,
    #[serde(default)]
    pub pattern: Vec<String>,
    #[serde(default)]
    pub jsx: Vec<String>,
    #[serde(default)]
    pub tokens: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JsxStylePropsConfig {
    #[default]
    All,
    Minimal,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsxFramework {
    React,
    Solid,
    SolidV2,
    Preact,
    Vue,
    Custom(String),
}

impl JsxFramework {
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::React => "react",
            Self::Solid => "solid",
            Self::SolidV2 => "solid-v2",
            Self::Preact => "preact",
            Self::Vue => "vue",
            Self::Custom(value) => value,
        }
    }

    #[must_use]
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Custom(_))
    }
}

impl Serialize for JsxFramework {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for JsxFramework {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Ok(match value.as_str() {
            "react" => Self::React,
            "solid" => Self::Solid,
            "solid-v2" => Self::SolidV2,
            "preact" => Self::Preact,
            "vue" => Self::Vue,
            _ => Self::Custom(value),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PrefixConfig {
    #[default]
    None,
    String(String),
    Object(PrefixOptions),
}

impl PrefixConfig {
    #[must_use]
    pub fn class_name(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value.as_str()),
            Self::Object(value) => value.class_name.as_deref(),
            Self::None => None,
        }
    }

    #[must_use]
    pub fn css_var(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value.as_str()),
            Self::Object(value) => value.css_var.as_deref(),
            Self::None => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefixOptions {
    #[serde(default)]
    pub class_name: Option<String>,
    #[serde(default)]
    pub css_var: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HashConfig {
    #[default]
    None,
    Bool(bool),
    Object(HashOptions),
}

impl HashConfig {
    #[must_use]
    pub fn css_var(&self) -> bool {
        match self {
            Self::Bool(value) => *value,
            Self::Object(value) => value.css_var,
            Self::None => false,
        }
    }

    #[must_use]
    pub fn class_name(&self) -> bool {
        match self {
            Self::Bool(value) => *value,
            Self::Object(value) => value.class_name,
            Self::None => false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashOptions {
    #[serde(default)]
    pub css_var: bool,
    #[serde(default)]
    pub class_name: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ConditionQuery {
    String(String),
    Nested(BTreeMap<String, ConditionQuery>),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternConfig {
    #[serde(default, rename = "jsxName")]
    pub jsx_name: Option<String>,
    #[serde(default)]
    pub jsx: Vec<JsxSpecifier>,
    #[serde(default)]
    pub properties: BTreeMap<String, PatternPropertyConfig>,
    #[serde(default, rename = "defaultValues")]
    pub default_values: Option<Value>,
    #[serde(default)]
    pub transform: Option<CallbackRef>,
    /// Pre-stringified `{ transform, defaultValues }` from the JS config loader
    /// (Rust never stringifies a JS function), embedded verbatim into codegen.
    #[serde(default, rename = "codegenSource")]
    pub codegen_source: Option<String>,
    #[serde(default)]
    pub strict: bool,
    #[serde(default)]
    pub blocklist: Vec<String>,
    #[serde(default)]
    pub deprecated: Option<Deprecated>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternPropertyConfig {
    #[serde(default)]
    pub r#type: Option<String>,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default)]
    pub property: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilityConfig {
    #[serde(default, rename = "className")]
    pub class_name: Option<String>,
    #[serde(default)]
    pub layer: Option<String>,
    #[serde(default)]
    pub deprecated: bool,
    #[serde(default)]
    pub shorthand: Option<StringOrStringArray>,
    #[serde(default)]
    pub values: Option<UtilityValues>,
    #[serde(default)]
    pub transform: Option<CallbackRef>,
    #[serde(default)]
    pub property: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StringOrStringArray {
    String(String),
    Array(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum UtilityValues {
    Category(String),
    Array(Vec<String>),
    Map(BTreeMap<String, Value>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum JsxSpecifier {
    String(String),
    Regex(SerializedRegex),
}

impl JsxSpecifier {
    #[must_use]
    pub fn as_string(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value.as_str()),
            Self::Regex(_) => None,
        }
    }

    #[must_use]
    pub fn as_regex(&self) -> Option<&SerializedRegex> {
        match self {
            Self::Regex(value) if value.kind == "regex" => Some(value),
            _ => None,
        }
    }
}

/// One `jsxMatchTag` rule. The last rule matching a JSX tag decides whether Panda extracts it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsxMatchTagRule {
    /// Tag name as written in source, such as `Button` or `UI.Button`.
    #[serde(default)]
    pub tag: Option<JsxSpecifier>,
    /// Import path the tag (or its namespace) comes from, as written in source.
    #[serde(default)]
    pub from: Option<JsxSpecifier>,
    /// Extract only these props.
    #[serde(default)]
    pub props: Option<Vec<String>>,
    #[serde(default)]
    pub ignore: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerializedRegex {
    pub kind: String,
    pub source: String,
    #[serde(default)]
    pub flags: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallbackRef {
    pub kind: String,
    #[serde(default)]
    pub id: Option<String>,
}

fn exclude_covers_outdir(exclude: &[String], outdir: &str) -> bool {
    let normalized = normalize_scan_path(outdir);
    exclude.iter().any(|pattern| {
        let pattern = normalize_scan_path(pattern);
        pattern == normalized
            || pattern == format!("{normalized}/**")
            || pattern == format!("**/{normalized}/**")
            || (pattern.ends_with("/**") && pattern.trim_end_matches("/**") == normalized)
    })
}

fn normalize_scan_path(path: &str) -> String {
    path.trim_start_matches("./")
        .trim_end_matches('/')
        .to_owned()
}
