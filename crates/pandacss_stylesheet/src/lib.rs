mod animation;
mod cascade;
mod conditions;
mod css_syntax;
mod emitter;
mod grouped;
mod layers;
mod numeric_value;
mod polyfill;
mod preflight;
mod selector;
mod selector_branches;
mod selector_parts;
mod selector_rank;
mod sort;
mod split_names;
mod static_css;
mod static_css_diagnostics;
mod style_rules;
mod writer;

pub use animation::visit_animation_names;
pub use emitter::{StyleReference, StyleReferences, UtilityStyleOverrides};
pub use layers::{has_layer_declaration, strip_layer_order_statements};
pub use pandacss_shared::{InlineKeyframe, PositionTryStyle, ViewTransitionStyle};
pub use selector::{PREFLIGHT_ROOT, ScopeMode, scope_selector, split_selector_list};
pub use sort::{SelectorTextOrder, order_decided_by_selector_text, order_properties};

use std::{ops::Range, sync::Arc};

use rustc_hash::{FxHashMap, FxHashSet};

use pandacss_config::UserConfig;
use pandacss_encoder::{Atom, EncodedRecipesSnapshot, RecipeStyleEntry, RecipeStyleGroupSnapshot};
use pandacss_shared::{Diagnostic, diagnostic_codes};
use pandacss_tokens::TokenDictionary;
use pandacss_utility::{Utility, UtilityOptions};
use serde_json::Value;

#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Compile-time stylesheet flags are independent toggles and map directly to host options"
)]
pub struct StylesheetOptions {
    pub minify: bool,
    pub include_static: bool,
    pub source_map: bool,
    pub emit_layer_declaration: bool,
    pub polyfill: bool,
    /// When set, `split_css` emits only the selected layers (and rebuilds the
    /// index `@layer` preamble + `@import` lines to match).
    pub layers: Option<Vec<StylesheetLayer>>,
}

impl Default for StylesheetOptions {
    fn default() -> Self {
        Self {
            minify: false,
            include_static: false,
            source_map: false,
            emit_layer_declaration: true,
            polyfill: false,
            layers: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StylesheetOutput {
    pub css: String,
    pub source_map: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub layer_ranges: StylesheetLayerRanges,
}

/// One split CSS file, relative to `outdir`.
#[derive(Debug, Clone)]
pub struct SplitCssFile {
    pub path: String,
    pub code: String,
}

#[derive(Debug, Clone, Default)]
pub struct SplitCssOutput {
    pub files: Vec<SplitCssFile>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StylesheetLayer {
    Reset,
    Base,
    Tokens,
    Recipes,
    Utilities,
}

impl StylesheetLayer {
    /// Map a cascade-layer name (`"reset"`, `"tokens"`, …) to its variant.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "reset" => Some(Self::Reset),
            "base" => Some(Self::Base),
            "tokens" => Some(Self::Tokens),
            "recipes" => Some(Self::Recipes),
            "utilities" => Some(Self::Utilities),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StylesheetLayerRanges {
    pub reset: Option<Range<usize>>,
    pub base: Option<Range<usize>>,
    pub tokens: Option<Range<usize>>,
    pub recipes: Option<Range<usize>>,
    pub utilities: Option<Range<usize>>,
}

impl StylesheetOutput {
    #[must_use]
    pub fn get_layer_css(&self, layers: &[StylesheetLayer]) -> String {
        let mut out = String::new();
        for layer in layers {
            let Some(css) = self.layer_css(*layer) else {
                continue;
            };
            out.push_str(css);
        }
        out
    }

    #[must_use]
    pub fn layer_css(&self, layer: StylesheetLayer) -> Option<&str> {
        self.layer_ranges
            .get(layer)
            .and_then(|range| self.css.get(range.clone()))
    }
}

impl StylesheetLayerRanges {
    #[must_use]
    pub fn get(&self, layer: StylesheetLayer) -> Option<&Range<usize>> {
        match layer {
            StylesheetLayer::Reset => self.reset.as_ref(),
            StylesheetLayer::Base => self.base.as_ref(),
            StylesheetLayer::Tokens => self.tokens.as_ref(),
            StylesheetLayer::Recipes => self.recipes.as_ref(),
            StylesheetLayer::Utilities => self.utilities.as_ref(),
        }
    }
}

pub struct StylesheetInput<'a> {
    pub config: &'a UserConfig,
    pub token_dictionary: Option<Arc<TokenDictionary>>,
    pub atoms: &'a [Atom],
    pub encoded_recipes: &'a EncodedRecipesSnapshot,
    pub static_encoded_recipes: Option<&'a EncodedRecipesSnapshot>,
    pub static_pattern_atoms: &'a [Atom],
    pub token_refs: &'a [String],
    /// Custom-utility transform styles by `(prop, value)`, from the snapshot.
    pub utility_styles: &'a emitter::UtilityStyleOverrides,
    pub view_transitions: &'a [ViewTransitionStyle],
    pub position_try: &'a [PositionTryStyle],
    pub inline_keyframes: &'a [InlineKeyframe],
}

/// An asset required by a selected style root, without a fabricated source location.
pub struct StyleRequirement {
    pub kind: &'static str,
    pub name: String,
    pub reason: String,
}

/// Dependencies of selected styles, collected without writing CSS.
pub struct StyleRequirements {
    pub requirements: Vec<StyleRequirement>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Collects dependencies using the same static expansion and declaration lowering as emission.
#[must_use]
pub fn collect_style_requirements(input: &StylesheetInput<'_>) -> StyleRequirements {
    let mut diagnostics = Vec::new();
    let dictionary = resolve_token_dictionary(
        input.config,
        input.token_dictionary.clone(),
        &mut diagnostics,
    );
    let utility = utility_from_config(input.config, dictionary.clone());
    let generated = static_css::expand(
        input.config,
        &utility,
        dictionary.as_deref(),
        &mut diagnostics,
    );
    let requirements =
        emitter::collect_style_requirements(input, &utility, dictionary.as_deref(), &generated);
    StyleRequirements {
        requirements,
        diagnostics,
    }
}

/// Whether the config requests any static CSS: top-level `staticCss.*` or
/// recipe-level `theme.*.staticCss`.
#[must_use]
pub fn has_static_css(config: &UserConfig) -> bool {
    static_css::has_static_css(config)
}

/// `minify_override` wins over `UserConfig.extra.minify` (default `false`); shared so NAPI/wasm can't drift.
#[must_use]
pub fn resolve_minify(config: &UserConfig, minify_override: Option<bool>) -> bool {
    minify_override.unwrap_or_else(|| {
        config
            .extra
            .get("minify")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    })
}

/// `polyfill_override` wins over `UserConfig.extra.polyfill` (default `false`); shared so NAPI/wasm can't drift.
#[must_use]
pub fn resolve_polyfill(config: &UserConfig, polyfill_override: Option<bool>) -> bool {
    polyfill_override.unwrap_or_else(|| {
        config
            .extra
            .get("polyfill")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    })
}

/// Compile the project's atoms + recipes (plus the static-CSS subset when
/// `include_static` is set) into a single stylesheet. Diagnostics for
/// unsupported config (layer-name collisions, …) are collected alongside the
/// CSS rather than failing the compile.
#[must_use]
pub fn compile(input: StylesheetInput<'_>, options: &StylesheetOptions) -> StylesheetOutput {
    let _span =
        tracing::trace_span!(target: "css", "emit_css", atom_count = input.atoms.len()).entered();
    let mut diagnostics = Vec::new();
    push_layer_collision_diagnostics(&input.config.layers, &mut diagnostics);

    // Use the caller's token dictionary, else build one from config (a build
    // failure degrades to no tokens + a diagnostic rather than aborting).
    let token_dictionary =
        resolve_token_dictionary(input.config, input.token_dictionary, &mut diagnostics);
    let utility = utility_from_config(input.config, token_dictionary.clone());

    let mut atoms = input.atoms.iter().collect::<Vec<_>>();
    let generated = if options.include_static {
        static_css::expand(
            input.config,
            &utility,
            token_dictionary.as_deref(),
            &mut diagnostics,
        )
    } else {
        Vec::new()
    };
    if !generated.is_empty() {
        atoms.reserve(generated.len());
        atoms.extend(generated.iter());
    }
    if options.include_static && !input.static_pattern_atoms.is_empty() {
        atoms.reserve(input.static_pattern_atoms.len());
        atoms.extend(input.static_pattern_atoms.iter());
    }

    let encoded_recipes = if options.include_static {
        if input.static_encoded_recipes.is_none() && static_css::has_static_recipes(input.config) {
            diagnostics.push(Diagnostic::warning(
                diagnostic_codes::STATIC_CSS_RECIPES_MISSING_SNAPSHOT,
                "staticCss.recipes requires a precomputed Project static recipe snapshot",
            ));
        }
        input.static_encoded_recipes.and_then(|static_recipes| {
            (!is_empty_encoded_recipes(static_recipes))
                .then(|| merge_encoded_recipes(input.encoded_recipes, static_recipes))
        })
    } else {
        None
    };

    let recipes = encoded_recipes.as_ref().unwrap_or(input.encoded_recipes);
    let emit_layer_declaration = options.emit_layer_declaration && !options.polyfill;
    let emitted = emitter::emit(
        emitter::EmitInput {
            config: input.config,
            utility: &utility,
            tokens: emitter::EmitTokenContext {
                dictionary: token_dictionary.as_deref(),
                refs: input.token_refs,
            },
            atoms,
            recipes,
            utility_styles: input.utility_styles,
            view_transitions: input.view_transitions,
            position_try: input.position_try,
            inline_keyframes: input.inline_keyframes,
        },
        emitter::EmitOptions {
            minify: options.minify,
            emit_layer_declaration,
            polyfill: options.polyfill,
        },
    );

    diagnostics.extend(emitted.diagnostics);

    StylesheetOutput {
        css: emitted.css,
        source_map: options.source_map.then(String::new),
        diagnostics,
        layer_ranges: emitted.layer_ranges,
    }
}

/// Compile only `theme.keyframes` CSS (no token vars or other layers).
///
/// `emit_layer_declaration` controls whether blocks are wrapped in
/// `@layer tokens { … }`. Unused-keyframe filtering follows config.
#[must_use]
pub fn compile_keyframes(
    input: StylesheetInput<'_>,
    options: &StylesheetOptions,
) -> StylesheetOutput {
    let mut diagnostics = Vec::new();
    let token_dictionary =
        resolve_token_dictionary(input.config, input.token_dictionary, &mut diagnostics);
    let utility = utility_from_config(input.config, token_dictionary.clone());

    let mut atoms = input.atoms.iter().collect::<Vec<_>>();
    let generated = if options.include_static {
        static_css::expand(
            input.config,
            &utility,
            token_dictionary.as_deref(),
            &mut diagnostics,
        )
    } else {
        Vec::new()
    };
    if !generated.is_empty() {
        atoms.reserve(generated.len());
        atoms.extend(generated.iter());
    }
    if options.include_static && !input.static_pattern_atoms.is_empty() {
        atoms.reserve(input.static_pattern_atoms.len());
        atoms.extend(input.static_pattern_atoms.iter());
    }

    let encoded_recipes = if options.include_static {
        input.static_encoded_recipes.and_then(|static_recipes| {
            (!is_empty_encoded_recipes(static_recipes))
                .then(|| merge_encoded_recipes(input.encoded_recipes, static_recipes))
        })
    } else {
        None
    };
    let recipes = encoded_recipes.as_ref().unwrap_or(input.encoded_recipes);
    let wrap_in_layer = options.emit_layer_declaration;
    let emitted = emitter::emit_keyframes(
        emitter::EmitInput {
            config: input.config,
            utility: &utility,
            tokens: emitter::EmitTokenContext {
                dictionary: token_dictionary.as_deref(),
                refs: input.token_refs,
            },
            atoms,
            recipes,
            utility_styles: input.utility_styles,
            view_transitions: input.view_transitions,
            position_try: input.position_try,
            inline_keyframes: input.inline_keyframes,
        },
        emitter::EmitKeyframesOptions {
            minify: options.minify,
            wrap_in_layer,
            polyfill: options.polyfill,
        },
    );

    StylesheetOutput {
        css: emitted.css,
        source_map: options.source_map.then(String::new),
        diagnostics,
        layer_ranges: emitted.layer_ranges,
    }
}

/// Split the compiled stylesheet into per-file outputs for `--splitting`: one
/// file per layer, one per recipe, plus `recipes.css` / `styles.css` index
/// files. Each file is written verbatim by the host (same model as artifacts).
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "split output orchestration is easier to audit as one ordered pipeline"
)]
pub fn split_css(input: &StylesheetInput<'_>, options: &StylesheetOptions) -> SplitCssOutput {
    let _span =
        tracing::trace_span!(target: "css", "split_css", atom_count = input.atoms.len()).entered();
    let mut diagnostics = Vec::new();
    push_layer_collision_diagnostics(&input.config.layers, &mut diagnostics);
    let token_dictionary = resolve_token_dictionary(
        input.config,
        input.token_dictionary.clone(),
        &mut diagnostics,
    );
    let utility = utility_from_config(input.config, token_dictionary.clone());

    let mut atoms = input.atoms.iter().collect::<Vec<_>>();
    let generated = if options.include_static {
        static_css::expand(
            input.config,
            &utility,
            token_dictionary.as_deref(),
            &mut diagnostics,
        )
    } else {
        Vec::new()
    };
    atoms.extend(generated.iter());
    if options.include_static {
        atoms.extend(input.static_pattern_atoms.iter());
    }

    let merged_recipes = if options.include_static {
        if input.static_encoded_recipes.is_none() && static_css::has_static_recipes(input.config) {
            diagnostics.push(Diagnostic::warning(
                diagnostic_codes::STATIC_CSS_RECIPES_MISSING_SNAPSHOT,
                "staticCss.recipes requires a precomputed Project static recipe snapshot",
            ));
        }
        input.static_encoded_recipes.and_then(|static_recipes| {
            (!is_empty_encoded_recipes(static_recipes))
                .then(|| merge_encoded_recipes(input.encoded_recipes, static_recipes))
        })
    } else {
        None
    };
    let recipes = merged_recipes.as_ref().unwrap_or(input.encoded_recipes);

    let mut full = emitter::emit(
        emitter::EmitInput {
            config: input.config,
            utility: &utility,
            tokens: emitter::EmitTokenContext {
                dictionary: token_dictionary.as_deref(),
                refs: input.token_refs,
            },
            atoms,
            recipes,
            utility_styles: input.utility_styles,
            view_transitions: input.view_transitions,
            position_try: input.position_try,
            inline_keyframes: input.inline_keyframes,
        },
        emitter::EmitOptions {
            minify: options.minify,
            emit_layer_declaration: options.emit_layer_declaration && !options.polyfill,
            polyfill: options.polyfill,
        },
    );

    diagnostics.extend(std::mem::take(&mut full.diagnostics));

    let selected = options.layers.as_deref();
    let layer_selected =
        |layer: StylesheetLayer| selected.is_none_or(|layers| layers.contains(&layer));

    let mut files: Vec<SplitCssFile> = Vec::new();
    let mut imports: Vec<String> = Vec::new();

    for (layer, file) in [
        (StylesheetLayer::Reset, "reset.css"),
        (StylesheetLayer::Base, "global.css"),
        (StylesheetLayer::Tokens, "tokens.css"),
        (StylesheetLayer::Utilities, "utilities.css"),
    ] {
        if !layer_selected(layer) {
            continue;
        }
        let css = full
            .layer_ranges
            .get(layer)
            .and_then(|range| full.css.get(range.clone()))
            .unwrap_or("");
        if !css.is_empty() {
            files.push(SplitCssFile {
                path: format!("styles/{file}"),
                code: ensure_trailing_newline(css),
            });
            imports.push(format!("@import './styles/{file}';"));
        }
    }

    if layer_selected(StylesheetLayer::Recipes) {
        let recipe_files = emitter::emit_recipe_split(
            input.config,
            &utility,
            recipes,
            options.minify,
            options.polyfill,
            full.polyfill_analyze.as_ref(),
        );
        if !recipe_files.is_empty() {
            let mut recipe_imports = Vec::with_capacity(recipe_files.len());
            let mut recipe_names = split_names::SplitNameRegistry::default();
            for (name, css) in &recipe_files {
                let file_name = recipe_names.allocate(name);
                recipe_imports.push(format!("@import './recipes/{file_name}.css';"));
                files.push(SplitCssFile {
                    path: format!("styles/recipes/{file_name}.css"),
                    code: ensure_trailing_newline(css),
                });
            }
            files.push(SplitCssFile {
                path: "styles/recipes.css".to_owned(),
                code: format!("{}\n", recipe_imports.join("\n")),
            });
            imports.push("@import './styles/recipes.css';".to_owned());
        }
    }

    if layer_selected(StylesheetLayer::Tokens) {
        let mut theme_names = split_names::SplitNameRegistry::default();
        for (theme_name, css) in theme_css_entries_from_dictionary(
            input.config,
            token_dictionary.as_deref(),
            options.minify,
        ) {
            if css.trim().is_empty() {
                continue;
            }
            let file_name = theme_names.allocate(&theme_name);
            files.push(SplitCssFile {
                path: format!("styles/themes/{file_name}.css"),
                code: ensure_trailing_newline(&css),
            });
        }
    }

    // `styles.css` entry: the @layer order declaration + the imports above.
    let mut index = if options.emit_layer_declaration && !options.polyfill {
        layer_order_declaration(&input.config.layers, selected)
    } else {
        String::new()
    };
    if !index.is_empty() {
        index.push('\n');
    }
    // Nested `@layer` blocks may not precede `@import`, so they get their own file.
    if !options.polyfill && layer_selected(StylesheetLayer::Recipes) {
        let declarations =
            cascade::CascadePlan::internal_declarations(&input.config.layers, options.minify);
        files.insert(
            0,
            SplitCssFile {
                path: "styles/layers.css".to_owned(),
                code: format!("{}\n", declarations.join("\n")),
            },
        );
        imports.insert(0, "@import './styles/layers.css';".to_owned());
    }
    if !imports.is_empty() {
        index.push_str(&imports.join("\n"));
        index.push('\n');
    }
    files.insert(
        0,
        SplitCssFile {
            path: "styles.css".to_owned(),
            code: index,
        },
    );

    SplitCssOutput { files, diagnostics }
}

/// Generate CSS custom-property overrides for a single configured theme.
///
/// # Errors
///
/// Returns an error when token dictionary construction fails.
pub fn theme_css(
    config: &UserConfig,
    theme_name: &str,
    minify: bool,
) -> Result<Option<String>, pandacss_tokens::TokenError> {
    let token_dictionary = TokenDictionary::from_config(config)?;
    Ok(theme_css_from_dictionary(
        config,
        token_dictionary.as_ref(),
        theme_name,
        minify,
    ))
}

#[must_use = "theme CSS is not emitted unless the returned string is written"]
pub fn theme_css_from_dictionary(
    config: &UserConfig,
    token_dictionary: Option<&TokenDictionary>,
    theme_name: &str,
    minify: bool,
) -> Option<String> {
    token_dictionary
        .and_then(|dictionary| emitter::emit_theme_css(config, dictionary, theme_name, minify))
}

#[must_use]
pub fn theme_css_entries_from_dictionary(
    config: &UserConfig,
    token_dictionary: Option<&TokenDictionary>,
    minify: bool,
) -> Vec<(String, String)> {
    config
        .themes
        .keys()
        .map(|theme_name| {
            let css = token_dictionary
                .and_then(|dictionary| {
                    emitter::emit_theme_css(config, dictionary, theme_name, minify)
                })
                .unwrap_or_default();
            (theme_name.clone(), css)
        })
        .collect()
}

fn ensure_trailing_newline(css: &str) -> String {
    if css.ends_with('\n') {
        css.to_owned()
    } else {
        format!("{css}\n")
    }
}

fn resolve_token_dictionary(
    config: &UserConfig,
    provided: Option<Arc<TokenDictionary>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Arc<TokenDictionary>> {
    if provided.is_some() {
        return provided;
    }
    match TokenDictionary::from_config(config) {
        Ok(dictionary) => dictionary.map(Arc::new),
        Err(error) => {
            diagnostics.push(Diagnostic::error(
                diagnostic_codes::TOKEN_DICTIONARY_BUILD_FAILED,
                format!("Failed to build token dictionary: {error}"),
            ));
            None
        }
    }
}

/// Return the cascade layer order declaration for all configured layers or a
/// selected subset.
#[must_use]
pub fn layer_order_declaration(
    layers: &pandacss_config::CascadeLayers,
    selected: Option<&[StylesheetLayer]>,
) -> String {
    let names: Vec<String> = layers
        .ordered()
        .iter()
        .filter_map(|(semantic, name)| {
            let layer = StylesheetLayer::from_name(semantic)?;
            selected
                .is_none_or(|selected_layers| selected_layers.contains(&layer))
                .then(|| (*name).to_owned())
        })
        .collect();
    if names.is_empty() {
        return String::new();
    }
    if names.len() <= 3 {
        return format!("@layer {};", names.join(", "));
    }
    if names.len() == 4 {
        return format!("@layer {},\n       {};", names[..3].join(", "), names[3]);
    }
    format!(
        "@layer {},\n       {},\n       {};",
        names[..3].join(", "),
        names[3..names.len() - 1].join(", "),
        names[names.len() - 1]
    )
}

/// Emits one warning per duplicate name when two or more semantic layers map
/// to the same string (e.g. `{reset: "x", base: "x"}`) — the output still
/// emits each block under the colliding name, matching v1's permissive
/// behavior. With only five layers a linear scan beats a `HashMap`.
fn push_layer_collision_diagnostics(
    layers: &pandacss_config::CascadeLayers,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let entries = layers.ordered();
    for (i, (_, name)) in entries.iter().enumerate() {
        // Report each colliding name once, at its first index; the scan below
        // already covers every later index sharing that name.
        if entries[..i].iter().any(|(_, prior)| prior == name) {
            continue;
        }
        let colliding = entries
            .iter()
            .filter_map(|(semantic, other)| (other == name).then_some(*semantic))
            .collect::<Vec<_>>();
        if colliding.len() > 1 {
            diagnostics.push(Diagnostic::warning(
                diagnostic_codes::LAYER_NAME_COLLISION,
                format!(
                    "layer name \"{name}\" is shared by {}; the cascade order becomes ambiguous",
                    colliding
                        .iter()
                        .map(|semantic| format!("layers.{semantic}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
    }
}

fn utility_from_config(config: &UserConfig, dictionary: Option<Arc<TokenDictionary>>) -> Utility {
    let mut utility = Utility::from_config_with_options(
        &config.utilities,
        UtilityOptions {
            separator: Some(config.separator().to_owned()),
            prefix: config.prefix.class_name().map(str::to_owned),
            tokens: dictionary,
            shorthands: config.shorthands,
            hash_class_names: config.hash.class_name(),
        },
    );
    utility.register_compositions(&config.theme);
    utility
}

/// Merge a static recipe snapshot into the dynamic one: recipe groups with the
/// same `(recipe, slot, class, conditions)` key have their entries
/// concatenated; atoms are unioned (deduped).
fn merge_encoded_recipes(
    base: &EncodedRecipesSnapshot,
    static_recipes: &EncodedRecipesSnapshot,
) -> EncodedRecipesSnapshot {
    let mut merged = base.clone();
    extend_recipe_groups(&mut merged.base, &static_recipes.base);
    extend_recipe_groups(&mut merged.variants, &static_recipes.variants);
    extend_recipe_groups(&mut merged.compounds, &static_recipes.compounds);

    let mut atom_set = FxHashSet::default();
    for atom in &merged.atomic {
        atom_set.insert(atom.clone());
    }
    for atom in &static_recipes.atomic {
        if atom_set.insert(atom.clone()) {
            merged.atomic.push(atom.clone());
        }
    }
    merged
}

fn is_empty_encoded_recipes(recipes: &EncodedRecipesSnapshot) -> bool {
    recipes.base.is_empty()
        && recipes.variants.is_empty()
        && recipes.compounds.is_empty()
        && recipes.atomic.is_empty()
}

/// Append `source` groups into `target`, merging entries into an existing
/// group when their `(recipe, slot, class, conditions)` key already exists.
fn extend_recipe_groups(
    target: &mut Vec<RecipeStyleGroupSnapshot>,
    source: &[RecipeStyleGroupSnapshot],
) {
    let mut indexes = FxHashMap::default();
    for (index, group) in target.iter().enumerate() {
        indexes.insert(recipe_group_key(group), index);
    }

    let target_len = target.len();
    let mut merges = Vec::new();
    let mut additions: Vec<RecipeStyleGroupSnapshot> = Vec::new();
    for group in source {
        let key = recipe_group_key(group);
        if let Some(index) = indexes.get(&key).copied() {
            if index < target_len {
                merges.push((index, group.entries.clone()));
            } else {
                let existing = &mut additions[index - target_len].entries;
                let entries = entries_not_in(existing, &group.entries);
                pandacss_encoder::append_in_authored_order(existing, entries);
            }
        } else {
            indexes.insert(key, target_len + additions.len());
            additions.push(group.clone());
        }
    }

    drop(indexes);
    for (index, entries) in merges {
        let entries = entries_not_in(&target[index].entries, &entries);
        pandacss_encoder::append_in_authored_order(&mut target[index].entries, entries);
    }
    insert_in_config_order(target, additions);
}

fn entries_not_in(
    existing: &[RecipeStyleEntry],
    incoming: &[RecipeStyleEntry],
) -> Vec<RecipeStyleEntry> {
    let declared = |entry: &RecipeStyleEntry| {
        (
            entry.prop.clone(),
            entry.value.clone(),
            entry.conditions.clone(),
            entry.important,
        )
    };
    let present = existing.iter().map(declared).collect::<FxHashSet<_>>();
    incoming
        .iter()
        .filter(|entry| !present.contains(&declared(entry)))
        .cloned()
        .collect()
}

/// Places each new group before the first group of its recipe and conditions
/// that comes later in the config, so later variants still win.
fn insert_in_config_order(
    target: &mut Vec<RecipeStyleGroupSnapshot>,
    additions: Vec<RecipeStyleGroupSnapshot>,
) {
    if additions.is_empty() {
        return;
    }
    let mut runs: FxHashMap<(&str, &[Box<str>]), Vec<usize>> = FxHashMap::default();
    for (index, group) in target.iter().enumerate() {
        runs.entry((&group.recipe, &group.conditions))
            .or_default()
            .push(index);
    }
    let mut slots = additions
        .into_iter()
        .map(|group| {
            let slot =
                runs.get(&(&*group.recipe, &*group.conditions))
                    .map_or(target.len(), |indexes| {
                        indexes
                            .iter()
                            .copied()
                            .find(|&index| target[index].position > group.position)
                            .unwrap_or_else(|| indexes[indexes.len() - 1] + 1)
                    });
            (slot, group)
        })
        .collect::<Vec<_>>();
    drop(runs);
    slots.sort_by_key(|(slot, _)| *slot);

    let mut slots = slots.into_iter().peekable();
    let mut merged = Vec::with_capacity(target.len() + slots.len());
    for (index, group) in std::mem::take(target).into_iter().enumerate() {
        while let Some((_, addition)) = slots.next_if(|(slot, _)| *slot == index) {
            merged.push(addition);
        }
        merged.push(group);
    }
    merged.extend(slots.map(|(_, addition)| addition));
    *target = merged;
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RecipeGroupKeyRef<'a> {
    recipe: &'a str,
    slot: Option<&'a str>,
    class_name: &'a str,
    conditions: &'a [Box<str>],
}

fn recipe_group_key(group: &RecipeStyleGroupSnapshot) -> RecipeGroupKeyRef<'_> {
    debug_assert!(
        group.slot.is_null() || group.slot.is_string(),
        "recipe group slots are encoded as null or string"
    );
    RecipeGroupKeyRef {
        recipe: &group.recipe,
        slot: group.slot.as_str(),
        class_name: &group.class_name,
        conditions: &group.conditions,
    }
}
