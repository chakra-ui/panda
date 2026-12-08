use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

use pandacss_config::{
    CompoundVariantConfig, ImportMap, JsxFramework, JsxMatchTagRule, JsxSpecifier,
    JsxStylePropsConfig, PatternConfig, RecipeConfig, VariantSelection,
};
use pandacss_extractor::{
    ExtractorConfig, JsxExtractionConfig, JsxKind, JsxStyleProps, JsxTagAction, JsxTagRule,
    Matcher as ExtractorMatcher, Matchers, NameMatcher as ExtractorNameMatcher, NamePattern,
};
use pandacss_literal::Literal;
use pandacss_recipes::{Recipe, SlotRecipe};
use pandacss_shared::css_properties::css_property_names;
use pandacss_shared::{PositionTryStyle, ViewTransitionStyle, capitalize, compile_js_regex};
use pandacss_tokens::{TokenDictionary, TokenError};
use pandacss_utility::{Utility, UtilityOptions};

use crate::patterns::PatternRegistry;
use crate::recipes::{RecipeRegistry, StyleResolver};
use crate::system::ConfigRecipe;
use crate::unknown_conditions::config_unknown_condition_diagnostics;
use crate::{ProjectConditionMatcher, Result, System, SystemError};

/// Compiles a user config into a [`System`]: extractor matchers, utility
/// metadata, conditions, and pattern/recipe registries. Reuses
/// `token_dictionary` if the caller already built one.
pub(crate) fn compile_system(
    config: &pandacss_config::UserConfig,
    token_dictionary: Option<Arc<TokenDictionary>>,
    config_fingerprint: Arc<str>,
    diagnostics: Vec<pandacss_shared::Diagnostic>,
) -> Result<System> {
    let entries = {
        let _span = tracing::trace_span!(target: "config", "config_entries").entered();
        ConfigDefinitions::from_config(config)?
    };
    let token_dictionary = match token_dictionary {
        Some(dictionary) => Some(dictionary),
        None => TokenDictionary::from_config(config)
            .map_err(config_error_from_token_error)?
            .map(Arc::new),
    };

    let utility = {
        let _span = tracing::trace_span!(target: "config", "config_utility").entered();
        let mut utility = Utility::from_config_with_options(
            &config.utilities,
            utility_options_from_config(config, token_dictionary.clone()),
        );
        utility.register_compositions(&config.theme);
        utility
    };

    let conditions =
        ProjectConditionMatcher::from_names(entries.condition_names.iter().map(String::as_str));
    let tag_rules = jsx_tag_rules(&config.jsx_match_tag)?;
    let mut extractor_config = ExtractorConfig::new(matchers_from_definitions(&entries)).with_jsx(
        jsx_extraction_config_from_definitions(config, &entries, &utility, tag_rules),
    );
    extractor_config.has_jsx_framework = config.jsx_framework.is_some();
    extractor_config.class_attribute = class_attribute_for_framework(config.jsx_framework.as_ref());
    extractor_config.token_dictionary = token_dictionary;
    config
        .prefix
        .class_name()
        .unwrap_or_default()
        .clone_into(&mut extractor_config.class_name_prefix);

    let (utility, empty_utility) = if utility.is_empty() {
        (None, Some(utility))
    } else {
        (Some(utility), None)
    };
    let patterns = {
        let _span = tracing::trace_span!(target: "config", "config_patterns").entered();
        PatternRegistry::from_definitions(&entries.patterns)
    };
    let recipes = {
        let _span = tracing::trace_span!(target: "config", "config_recipes").entered();
        RecipeRegistry::from_definitions(
            &entries.recipes,
            &entries.slot_recipes,
            &StyleResolver {
                utility: utility.as_ref(),
                conditions: &conditions,
                breakpoints: &entries.breakpoints,
                separator: config.separator(),
                hash_class_names: config.hash.class_name(),
            },
            config.prefix.class_name().unwrap_or_default(),
        )
    };

    let config_recipes = config_recipes_from_definitions(&entries.recipes);
    let config_slot_recipes = config_slot_recipes_from_definitions(&entries.slot_recipes);
    let mut diagnostics = diagnostics;
    diagnostics.extend(config_unknown_condition_diagnostics(
        config,
        &conditions,
        &config_recipes,
        &config_slot_recipes,
    ));

    Ok(System {
        extractor_config,
        jsx_framework: config.jsx_framework.clone(),
        utility,
        empty_utility,
        class_name_prefix: config.prefix.class_name().unwrap_or_default().to_owned(),
        conditions,
        breakpoints: entries.breakpoints,
        patterns,
        recipes,
        config_recipes,
        config_slot_recipes,
        keyframes: config
            .theme
            .keyframes
            .as_object()
            .map(|frames| frames.keys().cloned().collect())
            .unwrap_or_default(),
        view_transitions: theme_view_transitions(config),
        position_try: theme_position_try(config),
        optimize: config.optimize,
        hash_class_names: config.hash.class_name(),
        config_fingerprint,
        diagnostics,
    })
}

fn theme_position_try(config: &pandacss_config::UserConfig) -> BTreeMap<String, PositionTryStyle> {
    let prefix = config.prefix.class_name().unwrap_or_default();
    config
        .theme
        .position_try
        .iter()
        .filter_map(|(name, options)| {
            if name.is_empty() {
                return None;
            }
            let style = PositionTryStyle::from_named_options(name, options, prefix);
            (!style.is_empty()).then(|| (name.clone(), style))
        })
        .collect()
}

fn theme_view_transitions(
    config: &pandacss_config::UserConfig,
) -> BTreeMap<String, ViewTransitionStyle> {
    let prefix = config.prefix.class_name().unwrap_or_default();
    config
        .theme
        .view_transitions
        .iter()
        .filter_map(|(name, options)| {
            if name.is_empty() {
                return None;
            }
            let style = ViewTransitionStyle::from_named_options(name, options, prefix);
            (!style.is_empty()).then(|| (name.clone(), style))
        })
        .collect()
}

#[allow(clippy::needless_pass_by_value, reason = "used as a map_err callback")]
fn config_error_from_token_error(error: TokenError) -> SystemError {
    SystemError::Token(error)
}

#[derive(Debug, Clone)]
pub(crate) struct ConfigDefinitions {
    import_map: ImportMap,
    jsx_factory: String,
    jsx_names: Vec<String>,
    condition_names: Vec<String>,
    breakpoints: Vec<String>,
    patterns: Vec<PatternDefinition>,
    recipes: Vec<RecipeDefinition>,
    slot_recipes: Vec<SlotRecipeDefinition>,
}

#[derive(Debug, Clone)]
pub(crate) struct PatternDefinition {
    pub(crate) name: String,
    pub(crate) jsx_names: Vec<String>,
    pub(crate) jsx_regexes: Vec<Regex>,
    pub(crate) props: Vec<String>,
    pub(crate) property_styles: FxHashMap<String, bool>,
    pub(crate) default_values: Option<Literal>,
    pub(crate) requires_transform: bool,
    pub(crate) jsx_element: Option<String>,
    strict: bool,
    blocklist: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct RecipeDefinition {
    pub(crate) name: String,
    pub(crate) class_name: String,
    pub(crate) jsx_names: Vec<String>,
    pub(crate) jsx_regexes: Vec<Regex>,
    pub(crate) variant_props: Vec<String>,
    pub(crate) recipe: Recipe,
    index: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct SlotRecipeDefinition {
    pub(crate) name: String,
    pub(crate) class_name: String,
    pub(crate) jsx_names: Vec<String>,
    pub(crate) jsx_regexes: Vec<Regex>,
    pub(crate) variant_props: Vec<String>,
    pub(crate) recipe: SlotRecipe,
    index: u32,
}

impl ConfigDefinitions {
    fn from_config(config: &pandacss_config::UserConfig) -> Result<Self> {
        let import_map = config.import_map.clone().unwrap_or_default();
        let jsx_factory = config.jsx_factory().to_owned();
        let patterns = pattern_definitions_from_config(&config.patterns)?;
        let recipes = recipe_definitions(&config.theme.recipes)?;
        let slot_recipes = slot_recipe_definitions(&config.theme.slot_recipes)?;
        let jsx_names =
            jsx_names_from_definitions(&jsx_factory, &patterns, &recipes, &slot_recipes);
        let breakpoints = config.theme.breakpoint_names();

        Ok(Self {
            import_map,
            jsx_factory,
            jsx_names,
            condition_names: config.condition_names(),
            breakpoints,
            patterns,
            recipes,
            slot_recipes,
        })
    }
}

fn pattern_definitions_from_config(
    patterns: &BTreeMap<String, PatternConfig>,
) -> Result<Vec<PatternDefinition>> {
    patterns
        .iter()
        .map(|(name, config)| {
            let mut jsx_names = vec![
                config
                    .jsx_name
                    .clone()
                    .unwrap_or_else(|| capitalize(name).into_owned()),
            ];
            collect_jsx_strings(&config.jsx, &mut jsx_names);
            Ok(PatternDefinition {
                name: name.clone(),
                jsx_names,
                jsx_regexes: jsx_regexes(&config.jsx, &format!("patterns.{name}.jsx"))?,
                props: config.properties.keys().cloned().collect(),
                property_styles: config
                    .properties
                    .iter()
                    .map(|(name, property)| {
                        (
                            name.clone(),
                            matches!(property.r#type.as_deref(), Some("property" | "token")),
                        )
                    })
                    .collect(),
                default_values: config
                    .default_values
                    .as_ref()
                    .and_then(non_callback_literal_from_json),
                requires_transform: config.transform.is_some(),
                jsx_element: config
                    .extra
                    .get("jsxElement")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                strict: config.strict,
                blocklist: config.blocklist.clone(),
            })
        })
        .collect()
}

fn recipe_definitions(recipes: &BTreeMap<String, RecipeConfig>) -> Result<Vec<RecipeDefinition>> {
    let mut out = Vec::with_capacity(recipes.len());
    for (index, (name, config)) in recipes.iter().enumerate() {
        let literal = recipe_config_to_literal(config, false);
        let Some(recipe) = Recipe::from_literal_owned(literal) else {
            continue;
        };
        let class_name = config.class_name.as_deref().unwrap_or(name).to_owned();
        out.push(RecipeDefinition {
            name: name.clone(),
            class_name,
            jsx_names: recipe_jsx_names(name, config),
            jsx_regexes: jsx_regexes(&config.jsx, &format!("theme.recipes.{name}.jsx"))?,
            variant_props: config.variants.keys().cloned().collect(),
            recipe,
            index: u32::try_from(index).unwrap_or(u32::MAX),
        });
    }
    Ok(out)
}

fn slot_recipe_definitions(
    recipes: &BTreeMap<String, RecipeConfig>,
) -> Result<Vec<SlotRecipeDefinition>> {
    let mut out = Vec::with_capacity(recipes.len());
    for (index, (name, config)) in recipes.iter().enumerate() {
        let literal = recipe_config_to_literal(config, true);
        let Some(recipe) = SlotRecipe::from_literal_owned(literal) else {
            continue;
        };
        let class_name = config.class_name.as_deref().unwrap_or(name).to_owned();
        out.push(SlotRecipeDefinition {
            name: name.clone(),
            class_name,
            jsx_names: slot_recipe_jsx_names(name, config),
            jsx_regexes: jsx_regexes(&config.jsx, &format!("theme.slotRecipes.{name}.jsx"))?,
            variant_props: config.variants.keys().cloned().collect(),
            recipe,
            index: u32::try_from(index).unwrap_or(u32::MAX),
        });
    }
    Ok(out)
}

/// Records each config recipe's stable config path and declaration order.
fn config_recipe_keys<D, T: Clone>(
    prefix: &str,
    definitions: &[D],
    name: impl Fn(&D) -> &str,
    index: impl Fn(&D) -> u32,
    recipe: impl Fn(&D) -> &T,
) -> Vec<ConfigRecipe<T>> {
    let mut out = Vec::with_capacity(definitions.len());
    for definition in definitions {
        out.push((
            Arc::from(format!("{prefix}.{}", name(definition))),
            index(definition),
            recipe(definition).clone(),
        ));
    }
    out
}

fn config_recipes_from_definitions(recipes: &[RecipeDefinition]) -> Vec<ConfigRecipe<Recipe>> {
    config_recipe_keys(
        "theme.recipes",
        recipes,
        |recipe| recipe.name.as_str(),
        |recipe| recipe.index,
        |recipe| &recipe.recipe,
    )
}

fn config_slot_recipes_from_definitions(
    recipes: &[SlotRecipeDefinition],
) -> Vec<ConfigRecipe<SlotRecipe>> {
    config_recipe_keys(
        "theme.slotRecipes",
        recipes,
        |recipe| recipe.name.as_str(),
        |recipe| recipe.index,
        |recipe| &recipe.recipe,
    )
}

fn matchers_from_definitions(config: &ConfigDefinitions) -> Matchers {
    let mut jsx_kinds: FxHashMap<String, JsxKind> = FxHashMap::default();
    for pattern in &config.patterns {
        for name in &pattern.jsx_names {
            jsx_kinds.insert(name.clone(), JsxKind::Pattern);
        }
    }
    for recipe in &config.recipes {
        for name in &recipe.jsx_names {
            jsx_kinds.insert(name.clone(), JsxKind::Recipe);
        }
    }
    for recipe in &config.slot_recipes {
        for name in &recipe.jsx_names {
            jsx_kinds.insert(name.clone(), JsxKind::Recipe);
        }
    }
    Matchers {
        css: ExtractorMatcher {
            modules: config.import_map.css.clone(),
            names: ExtractorNameMatcher::only([
                "css",
                "cva",
                "sva",
                "viewTransition",
                "positionTry",
                "keyframes",
                "firstThatWorks",
            ]),
        },
        recipe: ExtractorMatcher {
            modules: config.import_map.recipe.clone(),
            names: ExtractorNameMatcher::Any,
        },
        pattern: ExtractorMatcher {
            modules: config.import_map.pattern.clone(),
            names: ExtractorNameMatcher::Any,
        },
        jsx: Some(ExtractorMatcher {
            modules: config.import_map.jsx.clone(),
            names: ExtractorNameMatcher::only(config.jsx_names.clone()),
        }),
        tokens: ExtractorMatcher {
            modules: config.import_map.tokens.clone(),
            names: ExtractorNameMatcher::only(["token"]),
        },
        jsx_factories: Some(vec![config.jsx_factory.clone()]),
        jsx_kinds,
    }
}

/// Flattens patterns, recipes, and slot recipes into the extractor's JSX
/// config: component names/regexes to match, plus each one's prop allowlist,
/// strict flag, and blocklist.
fn jsx_extraction_config_from_definitions(
    config: &pandacss_config::UserConfig,
    entries: &ConfigDefinitions,
    utility: &Utility,
    tag_rules: Vec<JsxTagRule>,
) -> JsxExtractionConfig {
    let mut component_names = FxHashSet::default();
    let mut component_regexes = Vec::new();
    let mut component_props = FxHashMap::default();
    let mut component_regex_props = Vec::new();
    let mut component_strict = FxHashSet::default();
    let mut component_regex_strict = Vec::new();
    let mut component_blocklist = FxHashMap::default();
    let mut component_regex_blocklist = Vec::new();

    for pattern in &entries.patterns {
        collect_component_entry(
            &pattern.jsx_names,
            &pattern.jsx_regexes,
            &pattern.props,
            &mut component_names,
            &mut component_regexes,
            &mut component_props,
            &mut component_regex_props,
        );
        collect_pattern_prop_controls(
            pattern,
            &mut component_strict,
            &mut component_regex_strict,
            &mut component_blocklist,
            &mut component_regex_blocklist,
        );
    }
    for recipe in &entries.recipes {
        collect_component_entry(
            &recipe.jsx_names,
            &recipe.jsx_regexes,
            &recipe.variant_props,
            &mut component_names,
            &mut component_regexes,
            &mut component_props,
            &mut component_regex_props,
        );
    }
    for recipe in &entries.slot_recipes {
        collect_component_entry(
            &recipe.jsx_names,
            &recipe.jsx_regexes,
            &recipe.variant_props,
            &mut component_names,
            &mut component_regexes,
            &mut component_props,
            &mut component_regex_props,
        );
    }

    let valid_style_props = valid_jsx_style_props_from_config(utility, &entries.condition_names);
    JsxExtractionConfig {
        style_props: jsx_style_props_from_config(config),
        component_names,
        component_regexes,
        component_regex_set: None,
        component_props,
        component_regex_props,
        component_regex_prop_set: None,
        component_strict,
        component_regex_strict,
        component_regex_strict_set: None,
        component_blocklist,
        component_regex_blocklist,
        component_regex_blocklist_set: None,
        valid_style_props,
        condition_names: entries.condition_names.iter().cloned().collect(),
        tag_rules,
    }
    .with_regex_sets()
}

fn collect_component_entry(
    jsx_names: &[String],
    jsx_regexes: &[Regex],
    props: &[String],
    component_names: &mut FxHashSet<String>,
    component_regexes: &mut Vec<Regex>,
    component_props: &mut FxHashMap<String, FxHashSet<String>>,
    component_regex_props: &mut Vec<(Regex, Arc<FxHashSet<String>>)>,
) {
    component_names.extend(jsx_names.iter().cloned());
    component_regexes.extend(jsx_regexes.iter().cloned());
    if props.is_empty() {
        return;
    }
    let props_set: FxHashSet<String> = props.iter().cloned().collect();
    for jsx_name in jsx_names {
        component_props
            .entry(jsx_name.clone())
            .or_default()
            .extend(props_set.iter().cloned());
    }
    let props_set = Arc::new(props_set);
    component_regex_props.extend(
        jsx_regexes
            .iter()
            .cloned()
            .map(|regex| (regex, Arc::clone(&props_set))),
    );
}

fn collect_pattern_prop_controls(
    pattern: &PatternDefinition,
    component_strict: &mut FxHashSet<String>,
    component_regex_strict: &mut Vec<Regex>,
    component_blocklist: &mut FxHashMap<String, FxHashSet<String>>,
    component_regex_blocklist: &mut Vec<(Regex, Arc<FxHashSet<String>>)>,
) {
    if pattern.strict {
        component_strict.extend(pattern.jsx_names.iter().cloned());
        component_regex_strict.extend(pattern.jsx_regexes.iter().cloned());
    }

    if pattern.blocklist.is_empty() {
        return;
    }

    let blocklist: FxHashSet<String> = pattern.blocklist.iter().cloned().collect();
    for jsx_name in &pattern.jsx_names {
        component_blocklist
            .entry(jsx_name.clone())
            .or_default()
            .extend(blocklist.iter().cloned());
    }
    let blocklist = Arc::new(blocklist);
    component_regex_blocklist.extend(
        pattern
            .jsx_regexes
            .iter()
            .cloned()
            .map(|regex| (regex, Arc::clone(&blocklist))),
    );
}

fn valid_jsx_style_props_from_config(
    utility: &Utility,
    condition_names: &[String],
) -> FxHashSet<String> {
    let mut props: FxHashSet<String> = css_property_names()
        .iter()
        .map(|prop| (*prop).to_owned())
        .collect();
    props.extend(utility.known_prop_names().map(str::to_owned));
    props.extend(
        condition_names
            .iter()
            .filter(|name| name.as_str() != "base")
            .cloned(),
    );
    props
}

fn jsx_style_props_from_config(config: &pandacss_config::UserConfig) -> JsxStyleProps {
    match config.jsx_style_props {
        Some(JsxStylePropsConfig::Minimal) => JsxStyleProps::Minimal,
        Some(JsxStylePropsConfig::None) => JsxStyleProps::None,
        _ => JsxStyleProps::All,
    }
}

fn class_attribute_for_framework(framework: Option<&JsxFramework>) -> &'static str {
    class_attribute_for_jsx_framework(framework.map(JsxFramework::as_str))
}

/// Solid/Vue use `class` on intrinsic elements; everything else `className`.
#[must_use]
pub fn class_attribute_for_jsx_framework(name: Option<&str>) -> &'static str {
    match name {
        Some("solid" | "solid-v2" | "vue") => "class",
        _ => "className",
    }
}

fn utility_options_from_config(
    config: &pandacss_config::UserConfig,
    token_dictionary: Option<Arc<TokenDictionary>>,
) -> UtilityOptions {
    UtilityOptions {
        separator: Some(config.separator().to_owned()),
        prefix: config.prefix.class_name().map(str::to_owned),
        tokens: token_dictionary,
        shorthands: config.shorthands,
        hash_class_names: config.hash.class_name(),
    }
}

fn collect_jsx_strings(items: &[JsxSpecifier], names: &mut Vec<String>) {
    names.extend(
        items
            .iter()
            .filter_map(JsxSpecifier::as_string)
            .map(str::to_owned),
    );
}

fn jsx_tag_rules(rules: &[JsxMatchTagRule]) -> Result<Vec<JsxTagRule>> {
    rules
        .iter()
        .enumerate()
        .map(|(index, rule)| {
            let path = format!("jsxMatchTag[{index}]");
            if rule.tag.is_none() && rule.from.is_none() {
                return Err(SystemError::config(format!("{path} needs `tag` or `from`")));
            }
            let action = match (&rule.props, rule.ignore) {
                (Some(_), true) => {
                    return Err(SystemError::config(format!(
                        "{path} can't set both `props` and `ignore`"
                    )));
                }
                (_, true) => JsxTagAction::Ignore,
                (props, false) => JsxTagAction::Include(
                    props
                        .as_ref()
                        .map(|props| Arc::new(props.iter().cloned().collect())),
                ),
            };
            Ok(JsxTagRule {
                tag: rule
                    .tag
                    .as_ref()
                    .map(|tag| name_pattern(tag, index))
                    .transpose()?,
                from: rule
                    .from
                    .as_ref()
                    .map(|from| name_pattern(from, index))
                    .transpose()?,
                action,
            })
        })
        .collect()
}

fn name_pattern(specifier: &JsxSpecifier, index: usize) -> Result<NamePattern> {
    match specifier {
        JsxSpecifier::String(name) => Ok(NamePattern::Exact(name.clone())),
        JsxSpecifier::Regex(regex) => compile_js_regex(&regex.source, &regex.flags)
            .map(NamePattern::Regex)
            .ok_or_else(|| {
                SystemError::regex(
                    "jsxMatchTag",
                    index,
                    format!("/{}/{}", regex.source, regex.flags),
                )
            }),
    }
}

fn jsx_regexes(items: &[JsxSpecifier], path: &str) -> Result<Vec<Regex>> {
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let Some(item) = item.as_regex() else {
            continue;
        };
        let regex = compile_js_regex(&item.source, &item.flags).ok_or_else(|| {
            SystemError::regex(path, index, format!("/{}/{}", item.source, item.flags))
        })?;
        out.push(regex);
    }
    Ok(out)
}

fn non_callback_literal_from_json(value: &Value) -> Option<Literal> {
    if value
        .as_object()
        .and_then(|object| object.get("kind"))
        .and_then(Value::as_str)
        .is_some_and(|kind| kind == "js-callback")
    {
        return None;
    }
    Literal::from_json_strict(value)
}

fn recipe_config_to_literal(config: &RecipeConfig, include_slots: bool) -> Literal {
    let mut entries = Vec::new();

    if include_slots && !config.slots.is_empty() {
        entries.push((
            "slots".to_owned(),
            Literal::Array(
                config
                    .slots
                    .iter()
                    .map(|slot| Literal::String(slot.clone()))
                    .collect(),
            ),
        ));
    }

    if let Some(base) = config.base.as_ref().and_then(Literal::from_json_strict) {
        entries.push(("base".to_owned(), base));
    }

    if !config.variants.is_empty() {
        entries.push(("variants".to_owned(), variants_to_literal(config)));
    }

    if !config.default_variants.is_empty() {
        entries.push((
            "defaultVariants".to_owned(),
            variant_selection_map_to_literal(&config.default_variants),
        ));
    }

    if !config.compound_variants.is_empty() {
        entries.push((
            "compoundVariants".to_owned(),
            Literal::Array(
                config
                    .compound_variants
                    .iter()
                    .filter_map(compound_variant_to_literal)
                    .collect(),
            ),
        ));
    }

    Literal::Object(entries)
}

fn variants_to_literal(config: &RecipeConfig) -> Literal {
    Literal::Object(
        config
            .variants
            .iter()
            .map(|(name, options)| {
                (
                    name.clone(),
                    Literal::Object(
                        options
                            .iter()
                            .filter_map(|(key, value)| {
                                Literal::from_json_strict(value).map(|value| (key.clone(), value))
                            })
                            .collect(),
                    ),
                )
            })
            .collect(),
    )
}

fn variant_selection_map_to_literal(values: &BTreeMap<String, VariantSelection>) -> Literal {
    Literal::Object(
        values
            .iter()
            .map(|(key, value)| (key.clone(), variant_selection_to_literal(value)))
            .collect(),
    )
}

fn compound_variant_to_literal(config: &CompoundVariantConfig) -> Option<Literal> {
    let mut entries: Vec<(String, Literal)> = config
        .conditions
        .iter()
        .map(|(key, value)| (key.clone(), variant_selection_to_literal(value)))
        .collect();
    entries.push(("css".to_owned(), Literal::from_json_strict(&config.css)?));
    if let Some(class_name) = &config.class_name {
        entries.push(("className".to_owned(), Literal::String(class_name.clone())));
    }
    Some(Literal::Object(entries))
}

fn variant_selection_to_literal(value: &VariantSelection) -> Literal {
    match value {
        VariantSelection::String(value) => Literal::String(value.clone()),
        VariantSelection::Number(value) => Literal::Number(*value),
        VariantSelection::Bool(value) => Literal::Bool(*value),
        VariantSelection::Array(values) => {
            Literal::Array(values.iter().map(variant_selection_to_literal).collect())
        }
    }
}

fn recipe_jsx_names(name: &str, recipe: &RecipeConfig) -> Vec<String> {
    let names: Vec<_> = recipe
        .jsx
        .iter()
        .filter_map(JsxSpecifier::as_string)
        .map(str::to_owned)
        .collect();
    if names.is_empty() {
        vec![capitalize(name).into_owned()]
    } else {
        names
    }
}

fn slot_recipe_jsx_names(name: &str, recipe: &RecipeConfig) -> Vec<String> {
    let capitalized = capitalize(name);
    let mut names = recipe_jsx_names(name, recipe);
    for slot in &recipe.slots {
        let slot_name = capitalize(slot);
        names.push(format!("{capitalized}.{slot_name}"));
        names.push(format!("{capitalized}{slot_name}"));
    }
    if recipe.slots.iter().all(|slot| slot != "root") {
        names.push(format!("{capitalized}.Root"));
        names.push(format!("{capitalized}Root"));
    }
    names
}

fn jsx_names_from_definitions(
    jsx_factory: &str,
    patterns: &[PatternDefinition],
    recipes: &[RecipeDefinition],
    slot_recipes: &[SlotRecipeDefinition],
) -> Vec<String> {
    let mut names = vec![jsx_factory.to_owned()];
    names.extend(
        pandacss_config::DEFAULT_JSX_COMPONENT_NAMES
            .iter()
            .map(|name| (*name).to_owned()),
    );
    names.extend(
        patterns
            .iter()
            .flat_map(|pattern| pattern.jsx_names.clone()),
    );
    names.extend(recipes.iter().flat_map(|recipe| recipe.jsx_names.clone()));
    names.extend(
        slot_recipes
            .iter()
            .flat_map(|recipe| recipe.jsx_names.clone()),
    );
    dedupe(names)
}

fn dedupe(names: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    names
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
        .collect()
}
