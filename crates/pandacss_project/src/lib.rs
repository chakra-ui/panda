//! High-level project façade — the entry point for Rust consumers and the binding layer.
//!
//! `Project` wires the extractor, recipes, and encoder into one stateful object: feed it
//! source files, and `parse_file` extracts usages, decomposes `cva()`/`sva()` recipes, and
//! encodes the styles into atoms. [`Project::atoms`] always returns the union of every
//! known file, so a removed or replaced file never leaves ghost atoms behind.
//!
//! ```rust,ignore
//! use pandacss_config::UserConfig;
//! use pandacss_project::Project;
//! use pandacss_system::System;
//!
//! let config = UserConfig::default();
//! let system = System::new(config)?;
//! let mut project = Project::new(system);
//! project.parse_file("button.tsx", "import {{ css }} from '@panda/css'; css({{ color: 'red' }});");
//! project.parse_file("card.tsx", /* … */);
//!
//! let atoms = project.atoms();
//! let recipes = project.recipes();
//! let summary = project.summary();
//! ```

mod build_info;
mod dependency_graph;
mod diagnostics;
mod parsed_file;

pub use diagnostics::append_usage_diagnostics;

use dependency_graph::{DependencyGraph, ResolutionRequest};
use diagnostics::{
    dynamic_style_value_diagnostic, push_config_recipe_nested_property_diagnostics,
    push_nested_property_diagnostic,
};

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::SmallVec;

use pandacss_config::UserConfig;
use pandacss_encoder::{Atom, Encoder, compare_atoms_by_emit_order};
use pandacss_extractor::{
    CrossFileDependency, CrossFileResolver, CrossFileSession, ExportInfo, LineIndex, MatchCategory,
    RetryOutcome, UnresolvedCrossFileDependency, extract,
};
use pandacss_fs::to_forward_slash;
use pandacss_literal::Literal;
use pandacss_recipes::{Recipe, SlotRecipe};
use pandacss_shared::css_properties::is_css_property;
use pandacss_shared::{
    InlineKeyframe, PositionTryStyle, ViewTransitionStyle, diagnostic_codes, hyphenate_property,
};
use pandacss_utility::{ShorthandPolicy, Utility};

/// Key into the utility-transform override map: `(prop, original_value)`. The
/// style object is a pure function of this key (conditions ride on the carrier
/// atom), so the map refcounts as a plain key→value union.
pub type UtilityStyleKey = (Box<str>, AtomValue);

pub use build_info::{
    BuildAtom, BuildInfo, BuildKeyframe, BuildValue, BuildViewTransition, DesignSystemDependency,
    ModuleEntry, SCHEMA_VERSION,
};
pub use pandacss_encoder::{
    EncodedRecipesSnapshot, RecipeStyleEntry, RecipeStyleGroup, RecipeStyleGroupSnapshot,
};
pub use pandacss_utility::{ResolvedUtilityValue, UtilityValueSource};
pub use parsed_file::ParsedFile;
pub(crate) type ProjectConditionMatcher = pandacss_encoder::ConditionSet;

use pandacss_shared::refcount::{refcount_add, refcount_remove};
use pandacss_system::{
    EncodedRecipes, EncodedRecipesCache, ParseTransforms, PatternStyles, PatternTransformFn,
    System, UtilityTransformFn, atom_value_summary, is_empty_style_object, literal_entries,
    resolved_atom_value, with_callback_target,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RecipeKey {
    pub(crate) file: Arc<str>,
    pub(crate) span_start: u32,
}

/// One project. Hold one per build / dev-server session and feed
/// every file through `parse_file`.
pub struct Project {
    system: Arc<System>,
    files: FxHashMap<Arc<str>, FileEntry>,
    /// Diagnostics from a source-transform attempt that failed before a new
    /// [`FileEntry`] could replace the last-good file state.
    parse_attempt_diagnostics: FxHashMap<Arc<str>, Vec<Diagnostic>>,
    /// Deduplicated union of every file's atoms, refcounted so [`Self::atoms`]
    /// is O(1) instead of re-walking every file on each save.
    atoms_cache: FxHashSet<Atom>,
    atom_counts: FxHashMap<Atom, u32>,
    /// Deduplicated union of every file's `utility_styles`, refcounted in
    /// lockstep with `atoms_cache` (see [`Self::add_file_state`]).
    utility_styles_cache: FxHashMap<UtilityStyleKey, Literal>,
    utility_styles_counts: FxHashMap<UtilityStyleKey, u32>,
    encoded_recipes_cache: EncodedRecipesCache,
    atoms_snapshot_cache: Option<Vec<Atom>>,
    encoded_recipes_snapshot_cache: Option<EncodedRecipesSnapshot>,
    static_encoded_recipes_snapshot_cache: Option<(
        serde_json::Value,
        bool,
        EncodedRecipesSnapshot,
        Vec<Diagnostic>,
    )>,
    token_refs_snapshot_cache: Option<Vec<String>>,
    /// Transform overrides for config-authored styles (`globalCss`, compositions, `staticCss`).
    config_utility_styles_cache: Option<ConfigUtilityStyles>,
    merged_utility_styles_snapshot_cache: Option<FxHashMap<UtilityStyleKey, Literal>>,
    parse_epoch: u64,
    dependencies: DependencyGraph,
    /// Recipes keyed by `(file, span)` so re-parsing a path drops every
    /// matching entry and span shifts don't leave orphans.
    config_recipes: BTreeMap<RecipeKey, Recipe>,
    config_slot_recipes: BTreeMap<RecipeKey, SlotRecipe>,
    inline_recipes: BTreeMap<RecipeKey, Recipe>,
    inline_slot_recipes: BTreeMap<RecipeKey, SlotRecipe>,
    inline_recipe_spans: FxHashMap<Arc<str>, SmallVec<[u32; 4]>>,
    inline_slot_recipe_spans: FxHashMap<Arc<str>, SmallVec<[u32; 4]>>,
    view_transitions: BTreeMap<RecipeKey, Vec<ViewTransitionStyle>>,
    view_transition_spans: FxHashMap<Arc<str>, SmallVec<[u32; 4]>>,
    view_transitions_snapshot_cache: Option<Vec<ViewTransitionStyle>>,
    position_try: BTreeMap<RecipeKey, Vec<PositionTryStyle>>,
    position_try_spans: FxHashMap<Arc<str>, SmallVec<[u32; 4]>>,
    position_try_snapshot_cache: Option<Vec<PositionTryStyle>>,
    inline_keyframes: BTreeMap<RecipeKey, Vec<InlineKeyframe>>,
    inline_keyframe_spans: FxHashMap<Arc<str>, SmallVec<[u32; 4]>>,
    inline_keyframes_snapshot_cache: Option<Vec<InlineKeyframe>>,
    config_diagnostics: Vec<Diagnostic>,
    /// Recipe snapshots hydrated from build info, keyed by source library
    /// name and merged into [`Self::stylesheet_snapshots`].
    hydrated_recipes: FxHashMap<Arc<str>, EncodedRecipesSnapshot>,
    /// Root-first hydration order. Local recipes are emitted after these entries.
    hydrated_recipe_order: Vec<Arc<str>>,
    hydrated_view_transitions: FxHashMap<Arc<str>, Vec<ViewTransitionStyle>>,
    hydrated_view_transition_order: Vec<Arc<str>>,
    hydrated_position_try: FxHashMap<Arc<str>, Vec<PositionTryStyle>>,
    hydrated_position_try_order: Vec<Arc<str>>,
    hydrated_keyframes: FxHashMap<Arc<str>, Vec<InlineKeyframe>>,
    hydrated_keyframes_order: Vec<Arc<str>>,
}

/// One consistent view of imported modules across a cold parse batch.
pub struct ParseBatch {
    cross_file: Option<CrossFileSession>,
}

pub struct ProjectStylesheetSnapshots<'a> {
    pub atoms: &'a [Atom],
    pub encoded_recipes: &'a EncodedRecipesSnapshot,
    pub static_encoded_recipes: &'a EncodedRecipesSnapshot,
    pub token_refs: &'a [String],
    /// Custom-utility transform styles by `(prop, value)`; `transform_atom`
    /// looks these up to emit one class per usage.
    pub utility_styles: &'a FxHashMap<UtilityStyleKey, Literal>,
    pub view_transitions: &'a [ViewTransitionStyle],
    pub position_try: &'a [PositionTryStyle],
    pub inline_keyframes: &'a [InlineKeyframe],
    pub diagnostics: Vec<Diagnostic>,
}

// Private so the bucket shape can change freely — [`ParsedFile`] is the public view.
struct FileEntry {
    /// Latest source text for this path (watch / treeshake). Empty for hydrated
    /// synthetic files.
    source: Arc<str>,
    source_hash: u64,
    parse_epoch: u64,
    cacheable: bool,
    atoms: FxHashSet<Atom>,
    encoded_recipes: EncodedRecipes,
    /// Custom-utility transform styles, refcounted alongside `atoms` so a
    /// carrier atom and its styles add/remove together.
    utility_styles: FxHashMap<UtilityStyleKey, Literal>,
    token_refs: Vec<String>,
    /// Top-level export facts for the build-info `exports` map. Empty for
    /// hydrated/synthetic files.
    exports: ExportInfo,
    diagnostics: Vec<Diagnostic>,
    report: ParseFileReport,
}

impl FileEntry {
    fn hydrated(atoms: FxHashSet<Atom>, token_refs: Vec<String>, parse_epoch: u64) -> Self {
        Self {
            source: Arc::from(""),
            source_hash: 0,
            parse_epoch,
            cacheable: true,
            atoms,
            encoded_recipes: EncodedRecipes::new(false),
            utility_styles: FxHashMap::default(),
            token_refs,
            exports: ExportInfo::default(),
            diagnostics: Vec::new(),
            report: ParseFileReport::default(),
        }
    }
}

#[derive(Clone, Copy)]
enum ParseMode {
    Replace,
    Additive,
}

impl Project {
    #[must_use]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "Project conceptually takes ownership of the System"
    )]
    pub fn new(system: System) -> Self {
        Self::with_system(Arc::new(system))
    }

    /// Keeps hydrated build info so a design system's styles still count.
    #[must_use]
    pub fn fork_without_sources(&self) -> Self {
        let mut fork = Self::with_system(Arc::clone(&self.system));
        fork.hydrated_recipes.clone_from(&self.hydrated_recipes);
        fork.hydrated_recipe_order
            .clone_from(&self.hydrated_recipe_order);
        fork.hydrated_view_transitions
            .clone_from(&self.hydrated_view_transitions);
        fork.hydrated_view_transition_order
            .clone_from(&self.hydrated_view_transition_order);
        fork.hydrated_position_try
            .clone_from(&self.hydrated_position_try);
        fork.hydrated_position_try_order
            .clone_from(&self.hydrated_position_try_order);
        fork.hydrated_keyframes.clone_from(&self.hydrated_keyframes);
        fork.hydrated_keyframes_order
            .clone_from(&self.hydrated_keyframes_order);

        let hydrated_files = self
            .files
            .iter()
            .filter(|(path, _)| path.starts_with(build_info::HYDRATED_FILE_PREFIX));
        for (path, entry) in hydrated_files {
            let entry = FileEntry::hydrated(
                entry.atoms.clone(),
                entry.token_refs.clone(),
                fork.parse_epoch,
            );
            fork.add_file_state(Arc::clone(path), entry, &[], &[]);
        }
        fork
    }

    fn with_system(system: Arc<System>) -> Self {
        let mut config_diagnostics = system.diagnostics().to_vec();
        push_config_recipe_nested_property_diagnostics(&system, &mut config_diagnostics);
        let config_recipes = system
            .config_recipes()
            .map(|(source, index, recipe)| {
                (
                    RecipeKey {
                        file: source,
                        span_start: index,
                    },
                    recipe.clone(),
                )
            })
            .collect();
        let config_slot_recipes = system
            .config_slot_recipes()
            .map(|(source, index, recipe)| {
                (
                    RecipeKey {
                        file: source,
                        span_start: index,
                    },
                    recipe.clone(),
                )
            })
            .collect();
        Self {
            system,
            files: FxHashMap::default(),
            parse_attempt_diagnostics: FxHashMap::default(),
            atoms_cache: FxHashSet::default(),
            atom_counts: FxHashMap::default(),
            utility_styles_cache: FxHashMap::default(),
            utility_styles_counts: FxHashMap::default(),
            encoded_recipes_cache: EncodedRecipesCache::default(),
            atoms_snapshot_cache: None,
            encoded_recipes_snapshot_cache: None,
            static_encoded_recipes_snapshot_cache: None,
            token_refs_snapshot_cache: None,
            config_utility_styles_cache: None,
            merged_utility_styles_snapshot_cache: None,
            parse_epoch: 0,
            dependencies: DependencyGraph::default(),
            config_recipes,
            config_slot_recipes,
            inline_recipes: BTreeMap::new(),
            inline_slot_recipes: BTreeMap::new(),
            inline_recipe_spans: FxHashMap::default(),
            inline_slot_recipe_spans: FxHashMap::default(),
            view_transitions: BTreeMap::new(),
            view_transition_spans: FxHashMap::default(),
            view_transitions_snapshot_cache: None,
            position_try: BTreeMap::new(),
            position_try_spans: FxHashMap::default(),
            position_try_snapshot_cache: None,
            inline_keyframes: BTreeMap::new(),
            inline_keyframe_spans: FxHashMap::default(),
            inline_keyframes_snapshot_cache: None,
            config_diagnostics,
            hydrated_recipes: FxHashMap::default(),
            hydrated_recipe_order: Vec::new(),
            hydrated_view_transitions: FxHashMap::default(),
            hydrated_view_transition_order: Vec::new(),
            hydrated_position_try: FxHashMap::default(),
            hydrated_position_try_order: Vec::new(),
            hydrated_keyframes: FxHashMap::default(),
            hydrated_keyframes_order: Vec::new(),
        }
    }

    /// # Panics
    /// Panics if the system `Arc` is already shared. Call right after
    /// [`Self::new`], before any clone of the system escapes.
    #[must_use]
    pub fn with_cross_file(mut self, resolver: CrossFileResolver) -> Self {
        Arc::get_mut(&mut self.system)
            .expect("project system is uniquely owned during construction")
            .set_cross_file(resolver);
        self
    }

    /// Extracts usages, decomposes recipes, and encodes atoms for `path`.
    /// Re-parsing a path *replaces* its previous bucket, so full rebuilds
    /// clear stale styles.
    pub fn parse_file(&mut self, path: &str, source: &str) -> ParseFileReport {
        self.parse_file_with(path, source, ParseTransforms::default())
    }

    /// Start an ordered cold batch with one consistent cross-file view.
    /// Every source path must already be visible to the resolver.
    #[must_use]
    pub fn parse_batch(&self) -> ParseBatch {
        ParseBatch {
            cross_file: self.cross_file_session(),
        }
    }

    fn cross_file_session(&self) -> Option<CrossFileSession> {
        self.system
            .extractor_config()
            .cross_file
            .as_ref()
            .map(CrossFileResolver::session)
    }

    /// [`Self::parse_file`] with transform callbacks, rebuilt fresh per call
    /// since the closures capture the caller's JS environment.
    pub fn parse_file_with(
        &mut self,
        path: &str,
        source: &str,
        transforms: ParseTransforms<'_>,
    ) -> ParseFileReport {
        let source_hash = hash_source(source);
        let is_new_file = !self.files.contains_key(path);
        self.mark_affected(path, Some(source_hash), is_new_file);
        let cross_file = self.cross_file_session();
        self.parse_file_inner(
            path,
            source,
            source_hash,
            cross_file.as_ref(),
            transforms,
            ParseMode::Replace,
        )
    }

    /// Parse one file within an existing cold [`ParseBatch`].
    pub fn parse_file_in_batch(
        &mut self,
        path: &str,
        source: &str,
        batch: &ParseBatch,
        transforms: ParseTransforms<'_>,
    ) -> ParseFileReport {
        let source_hash = hash_source(source);
        if self.files.contains_key(path) {
            self.mark_affected(path, Some(source_hash), false);
        }
        self.parse_file_inner(
            path,
            source,
            source_hash,
            batch.cross_file.as_ref(),
            transforms,
            ParseMode::Replace,
        )
    }

    /// Stateless extraction with this project's matchers and token dictionary —
    /// no encoding, no recipe decomposition, no registration. Backs
    /// `compiler.extractFileSource(...)` on the bindings.
    #[must_use]
    pub fn extract(&self, path: &str, source: &str) -> pandacss_extractor::ExtractUsage {
        extract(source, path, self.system.extractor_config())
    }

    #[allow(
        clippy::too_many_lines,
        reason = "single-pass dispatch over every extracted call/jsx kind"
    )]
    fn parse_file_inner(
        &mut self,
        path: &str,
        source: &str,
        source_hash: u64,
        cross_file: Option<&CrossFileSession>,
        transforms: ParseTransforms<'_>,
        mode: ParseMode,
    ) -> ParseFileReport {
        let ParseTransforms {
            source: source_transform,
            pattern: mut pattern_transform,
            utility: utility_transform,
        } = transforms;
        let span = tracing::trace_span!(
            "file_parse",
            path = path,
            source_len = source.len(),
            cache_hit = tracing::field::Empty
        );
        let _guard = span.enter();
        if self.files.get(path).is_some_and(|entry| {
            entry.cacheable
                && entry.source_hash == source_hash
                && entry.parse_epoch == self.parse_epoch
        }) {
            span.record("cache_hit", true);
            self.parse_attempt_diagnostics.remove(path);
            return self.files.get(path).expect("checked above").report.clone();
        }
        span.record("cache_hit", false);
        let mode = if self
            .files
            .get(path)
            .is_some_and(|entry| entry.parse_epoch != self.parse_epoch)
        {
            ParseMode::Replace
        } else {
            mode
        };

        let transformed_source;
        let source = match source_transform {
            Some(transform) => match transform(path, source) {
                Ok(Some(next)) => {
                    transformed_source = next;
                    transformed_source.as_str()
                }
                Ok(None) => source,
                Err(mut diagnostic) => {
                    if diagnostic.file.is_none() {
                        diagnostic.file = Some(path.to_owned());
                    }
                    self.parse_attempt_diagnostics
                        .insert(Arc::from(path), vec![diagnostic.clone()]);
                    return ParseFileReport {
                        css_calls: 0,
                        cva_calls: 0,
                        sva_calls: 0,
                        jsx_usages: 0,
                        diagnostics: vec![diagnostic],
                    };
                }
            },
            None => source,
        };

        let result = {
            let compiled = self.system.as_ref();
            let mut raw_transform = |name: &str, styles: &Literal| {
                compiled
                    .pattern_styles(name, styles, pattern_transform.as_deref_mut())
                    .map(|resolved| resolved.map(|resolved| resolved.styles))
                    .map_err(|diagnostic| {
                        let (pattern_name, _) = compiled.pattern_transform_input(name, styles);
                        with_callback_target(diagnostic, "pattern", pattern_name, None)
                    })
            };
            let mut resolve_recipe_raw = |factory: &str, config: &Literal, props: &Literal| {
                pandacss_system::resolve_inline_recipe_raw(&self.system, factory, config, props)
            };
            pandacss_extractor::extract_with_raw_resolvers_in_session(
                source,
                path,
                self.system.extractor_config(),
                cross_file,
                Some(&mut raw_transform),
                &mut resolve_recipe_raw,
            )
        };
        let token_refs = result
            .token_refs
            .iter()
            .filter(|token_ref| token_ref.needs_css_var)
            .map(|token_ref| token_ref.path.clone())
            .collect::<Vec<_>>();
        // Feeds build-info barrel resolution.
        let exports = result.exports;
        let dependencies = result.dependencies;
        let unresolved_dependencies = result.unresolved_dependencies;

        let mut diagnostics = result.diagnostics;
        let line_index = LineIndex::new(source);
        append_usage_diagnostics(
            &self.system,
            &result.calls,
            &result.jsx,
            &line_index,
            &mut diagnostics,
        );
        let mut report = ParseFileReport {
            css_calls: 0,
            cva_calls: 0,
            sva_calls: 0,
            jsx_usages: 0,
            diagnostics: diagnostics.clone(),
        };

        if matches!(mode, ParseMode::Replace) {
            // Drop first, or removed styles survive as ghost atoms.
            self.drop_file_state(path);
        }

        let path_key: Arc<str> = Arc::from(path);

        let compiled = self.system.as_ref();
        let mut encoder = Encoder::with_conditions(compiled.conditions().clone());
        let mut encoded_recipes = EncodedRecipes::new(compiled.optimize().smart_compound_variants);
        let empty_object = Literal::Object(Vec::new());
        let diagnose_unextractable_calls = !compiled.extractor_config().has_jsx_framework;
        // Each call's warning is flushed when the next one starts, so `continue` can't skip it.
        let mut last_span = None;
        for call in result.calls {
            push_nested_property_diagnostic(
                &mut encoder,
                compiled,
                last_span.replace(call.span),
                &line_index,
                &mut report.diagnostics,
            );
            if diagnose_unextractable_calls
                && call.category != MatchCategory::Recipe
                && call.data.iter().any(Option::is_none)
            {
                report.diagnostics.push(dynamic_style_value_diagnostic(
                    call.category,
                    &call.name,
                    call.span,
                    &line_index,
                ));
            }
            // Each match arm consumes exactly the args it needs from `data`.
            let data = call.data;
            match (call.category, call.name.as_str()) {
                (MatchCategory::Css, "css") => {
                    // css() merges every arg (last-wins) at runtime, so emit
                    // every arg's atoms, not just the first.
                    let mut processed = false;
                    for arg in data.into_iter().flatten() {
                        self.system.process_css_arg(&mut encoder, &arg);
                        processed = true;
                    }
                    if processed {
                        report.css_calls += 1;
                    }
                }
                (MatchCategory::Css, "cva") => {
                    let Some(arg) = data.into_iter().next().flatten() else {
                        continue;
                    };
                    let _span =
                        tracing::trace_span!(target: "encode", "recipe_resolution", kind = "cva")
                            .entered();
                    if let Some(recipe) = Recipe::from_literal_owned(arg) {
                        self.system.process_recipe_atoms(&mut encoder, &recipe);
                        self.inline_recipes.insert(
                            RecipeKey {
                                file: Arc::clone(&path_key),
                                span_start: call.span.start,
                            },
                            recipe,
                        );
                        self.inline_recipe_spans
                            .entry(Arc::clone(&path_key))
                            .or_default()
                            .push(call.span.start);
                        report.cva_calls += 1;
                    }
                }
                (MatchCategory::Css, "sva") => {
                    let Some(arg) = data.into_iter().next().flatten() else {
                        continue;
                    };
                    let _span =
                        tracing::trace_span!(target: "encode", "recipe_resolution", kind = "sva")
                            .entered();
                    if let Some(recipe) = SlotRecipe::from_literal_owned(arg) {
                        self.system.process_slot_recipe_atoms(&mut encoder, &recipe);
                        self.inline_slot_recipes.insert(
                            RecipeKey {
                                file: Arc::clone(&path_key),
                                span_start: call.span.start,
                            },
                            recipe,
                        );
                        self.inline_slot_recipe_spans
                            .entry(Arc::clone(&path_key))
                            .or_default()
                            .push(call.span.start);
                        report.sva_calls += 1;
                    }
                }
                (MatchCategory::Css, "positionTry") => {
                    let Some(arg) = data.into_iter().next().flatten() else {
                        continue;
                    };
                    let prefix = self.system.class_name_prefix();
                    let styles: Vec<_> = arg
                        .runtime_values()
                        .into_iter()
                        .filter_map(|value| match value {
                            Literal::Object(_) => {
                                Some(PositionTryStyle::from_options(&value.to_json(), prefix))
                            }
                            Literal::String(name) => self.system.position_try(name).cloned(),
                            _ => None,
                        })
                        .filter(|style| !style.is_empty())
                        .collect();
                    if styles.is_empty() {
                        continue;
                    }
                    self.position_try.insert(
                        RecipeKey {
                            file: Arc::clone(&path_key),
                            span_start: call.span.start,
                        },
                        styles,
                    );
                    self.position_try_spans
                        .entry(Arc::clone(&path_key))
                        .or_default()
                        .push(call.span.start);
                }
                (MatchCategory::Css, "viewTransition") => {
                    let Some(arg) = data.into_iter().next().flatten() else {
                        continue;
                    };
                    let prefix = self.system.class_name_prefix();
                    let styles: Vec<_> = arg
                        .runtime_values()
                        .into_iter()
                        .filter_map(|value| match value {
                            Literal::Object(_) => {
                                Some(ViewTransitionStyle::from_options(&value.to_json(), prefix))
                            }
                            Literal::String(name) => self.system.view_transition(name).cloned(),
                            _ => None,
                        })
                        .filter(|style| !style.is_empty())
                        .collect();
                    if styles.is_empty() {
                        continue;
                    }
                    self.view_transitions.insert(
                        RecipeKey {
                            file: Arc::clone(&path_key),
                            span_start: call.span.start,
                        },
                        styles,
                    );
                    self.view_transition_spans
                        .entry(Arc::clone(&path_key))
                        .or_default()
                        .push(call.span.start);
                }
                (MatchCategory::Css, "keyframes") => {
                    let Some(arg) = data.into_iter().next().flatten() else {
                        continue;
                    };
                    let prefix = self.system.class_name_prefix();
                    let styles: Vec<_> = arg
                        .runtime_values()
                        .into_iter()
                        .filter_map(|value| match value {
                            Literal::Object(_) => {
                                Some(InlineKeyframe::from_options(&value.to_json(), prefix))
                            }
                            _ => None,
                        })
                        .filter(|style| !style.is_empty())
                        .collect();
                    if styles.is_empty() {
                        continue;
                    }
                    self.inline_keyframes.insert(
                        RecipeKey {
                            file: Arc::clone(&path_key),
                            span_start: call.span.start,
                        },
                        styles,
                    );
                    self.inline_keyframe_spans
                        .entry(Arc::clone(&path_key))
                        .or_default()
                        .push(call.span.start);
                }
                (MatchCategory::Pattern, _) => {
                    // A missing/non-object arg (`center()`, dynamic props) still
                    // renders the pattern's base styles via the empty object.
                    let arg = data.into_iter().next().flatten();
                    let arg = arg
                        .as_ref()
                        .filter(|literal| matches!(literal, Literal::Object(_)))
                        .unwrap_or(&empty_object);
                    match compiled.pattern_styles(&call.name, arg, pattern_transform.as_deref_mut())
                    {
                        Ok(Some(resolved)) => self.system.process_style_props(
                            &mut encoder,
                            &resolved.styles,
                            pattern_shorthand_policy(&resolved),
                        ),
                        Ok(None) => {}
                        Err(diagnostic) => report.diagnostics.push(with_callback_target(
                            diagnostic, "pattern", &call.name, None,
                        )),
                    }
                }
                (MatchCategory::Recipe, _) => {
                    let arg = data.into_iter().next().flatten();
                    // A non-object arg carries no variant selection — fall
                    // back to the empty object so base + defaults resolve.
                    let arg = arg
                        .as_ref()
                        .filter(|literal| matches!(literal, Literal::Object(_)))
                        .unwrap_or(&empty_object);
                    let _span = tracing::trace_span!(
                        target: "encode",
                        "recipe_resolution",
                        kind = "call",
                        name = call.name.as_str()
                    )
                    .entered();
                    compiled.process_recipe_usage(&mut encoded_recipes, &call.name, arg);
                }
                (MatchCategory::Jsx, _) => {
                    let factory_kind = call.jsx_factory_kind;
                    let style_arg = data
                        .get(factory_kind.style_arg_index())
                        .and_then(Option::as_ref)
                        .or_else(|| data.first().and_then(Option::as_ref));
                    let options = data
                        .get(factory_kind.options_arg_index())
                        .and_then(Option::as_ref);
                    let default_props = default_props_from_options(options);

                    if let Some(recipe_name) = call.jsx_recipe_ident.as_deref()
                        && let Some(default_props) = default_props
                    {
                        if let Some(style_props) =
                            compiled.recipe_style_props(&[recipe_name], default_props)
                        {
                            self.system.process_default_prop_styles(
                                &mut encoder,
                                &style_props,
                                &[],
                            );
                        }

                        compiled.process_recipe_usage(
                            &mut encoded_recipes,
                            recipe_name,
                            default_props,
                        );

                        report.jsx_usages += 1;
                        continue;
                    }
                    let style = jsx_factory_static_style(style_arg);
                    let mut inline_recipe = None;
                    match style {
                        Some(JsxFactoryStaticStyle::Style(style)) => {
                            self.system.process_style_props(
                                &mut encoder,
                                style,
                                ShorthandPolicy::UserFacing,
                            );
                        }
                        Some(JsxFactoryStaticStyle::Recipe(config)) => {
                            let Some(recipe) = Recipe::from_literal(config) else {
                                continue;
                            };
                            self.system.process_recipe_atoms(&mut encoder, &recipe);
                            inline_recipe = Some(recipe);
                        }
                        None if default_props.is_none() => continue,
                        None => {}
                    }
                    if let Some(default_props) = default_props {
                        let variants = inline_recipe
                            .as_ref()
                            .map_or(&[][..], |recipe| recipe.variants.as_slice());
                        self.system.process_default_prop_styles(
                            &mut encoder,
                            default_props,
                            variants,
                        );
                    }
                    if let Some(recipe) = inline_recipe {
                        self.inline_recipes.insert(
                            RecipeKey {
                                file: Arc::clone(&path_key),
                                span_start: call.span.start,
                            },
                            recipe,
                        );
                        self.inline_recipe_spans
                            .entry(Arc::clone(&path_key))
                            .or_default()
                            .push(call.span.start);
                    }
                    report.jsx_usages += 1;
                }
                _ => {}
            }
        }

        for jsx in result.jsx {
            push_nested_property_diagnostic(
                &mut encoder,
                compiled,
                last_span.replace(jsx.span),
                &line_index,
                &mut report.diagnostics,
            );
            let recipe_names = compiled.jsx_recipe_names(&jsx.name);
            if !recipe_names.is_empty() {
                let _span = tracing::trace_span!(
                    target: "encode",
                    "recipe_resolution",
                    kind = "jsx",
                    name = jsx.name.as_str(),
                    recipe_count = recipe_names.len()
                )
                .entered();
                if let Some(style_props) = compiled.recipe_style_props(&recipe_names, &jsx.data) {
                    self.system.process_style_props(
                        &mut encoder,
                        &style_props,
                        ShorthandPolicy::Internal,
                    );
                }
                for recipe_name in &recipe_names {
                    compiled.process_recipe_usage(&mut encoded_recipes, recipe_name, &jsx.data);
                }
                report.jsx_usages += 1;
                continue;
            }

            match compiled.pattern_styles(&jsx.name, &jsx.data, pattern_transform.as_deref_mut()) {
                Ok(Some(resolved)) => self.system.process_style_props(
                    &mut encoder,
                    &resolved.styles,
                    pattern_shorthand_policy(&resolved),
                ),
                Ok(None) => {}
                Err(diagnostic) => report
                    .diagnostics
                    .push(with_callback_target(diagnostic, "pattern", &jsx.name, None)),
            }
            report.jsx_usages += 1;
        }

        push_nested_property_diagnostic(
            &mut encoder,
            compiled,
            last_span,
            &line_index,
            &mut report.diagnostics,
        );
        let mut atoms = encoder.into_atoms();
        let mut utility_styles = FxHashMap::default();
        if let Some(transform) = utility_transform {
            let utility = compiled.utility();
            atoms = transform_atoms(
                atoms,
                utility,
                transform,
                &mut utility_styles,
                &mut report.diagnostics,
            );
            encoded_recipes.transform_utilities(
                utility,
                compiled.conditions(),
                compiled.breakpoints(),
                transform,
                &mut report.diagnostics,
            );
        }

        for diagnostic in &mut report.diagnostics {
            if diagnostic.file.is_none() {
                diagnostic.file = Some(path.to_owned());
            }
        }

        let entry = FileEntry {
            source: Arc::from(source),
            source_hash,
            parse_epoch: self.parse_epoch,
            cacheable: !report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == diagnostic_codes::TRANSFORM_CALLBACK_FAILED),
            atoms,
            encoded_recipes,
            utility_styles,
            token_refs,
            exports,
            diagnostics: report.diagnostics.clone(),
            report: report.clone(),
        };
        self.parse_attempt_diagnostics.remove(path);
        match mode {
            ParseMode::Replace => {
                self.add_file_state(path_key, entry, &dependencies, &unresolved_dependencies);
            }
            ParseMode::Additive => {
                self.add_file_state_additive(
                    path_key,
                    entry,
                    &dependencies,
                    &unresolved_dependencies,
                );
            }
        }
        report
    }

    /// Records a read miss for `path`. Last-good state stays; the error shows
    /// on `get_file` until a later parse succeeds or `remove_file` runs.
    pub fn record_read_failure(&mut self, path: &str, err: &std::io::Error) -> ParseFileReport {
        let code = if err.kind() == std::io::ErrorKind::NotFound {
            diagnostic_codes::SOURCE_NOT_FOUND
        } else {
            diagnostic_codes::SOURCE_READ_FAILED
        };
        let mut diagnostic = Diagnostic::warning(code, format!("failed to read `{path}`: {err}"));
        diagnostic.file = Some(path.to_owned());
        self.parse_attempt_diagnostics
            .insert(Arc::from(path), vec![diagnostic.clone()]);
        ParseFileReport {
            css_calls: 0,
            cva_calls: 0,
            sva_calls: 0,
            jsx_usages: 0,
            diagnostics: vec![diagnostic],
        }
    }

    /// Whether [`Self::refresh_file`] can do anything for `path`. Hosts check
    /// this before reading, so unrelated files (`.DS_Store`) are never read.
    #[must_use]
    pub fn is_refresh_candidate(&self, path: &str) -> bool {
        self.files.contains_key(path)
            || self.is_folded_dependency(path)
            || self.has_requests_waiting_on(path)
    }

    /// Mirrors the importer lookup in [`Self::mark_affected`].
    fn is_folded_dependency(&self, path: &str) -> bool {
        self.dependency_key(path)
            .is_some_and(|key| self.dependencies.contains_dependency(&key))
    }

    /// Mirrors the guard in [`Self::retry_requests_waiting_on`].
    fn has_requests_waiting_on(&self, path: &str) -> bool {
        self.dependencies.has_unresolved()
            && self
                .system
                .extractor_config()
                .cross_file
                .as_ref()
                .is_some_and(|resolver| !self.requests_waiting_on(resolver, path).is_empty())
    }

    /// Re-parses `path` only if it's already known. Watch-mode contract:
    /// filter file-change events through this and edits to untracked files
    /// are ignored automatically.
    pub fn refresh_file(&mut self, path: &str, source: &str) -> bool {
        self.refresh_file_with(path, source, ParseTransforms::default())
    }

    pub fn refresh_file_with(
        &mut self,
        path: &str,
        source: &str,
        transforms: ParseTransforms<'_>,
    ) -> bool {
        let source_hash = hash_source(source);
        if !self.files.contains_key(path) {
            // Untracked modules (outside `include`) still feed folded values.
            self.mark_affected(path, Some(source_hash), true);
            return false;
        }
        self.mark_affected(path, Some(source_hash), false);
        let cross_file = self.cross_file_session();
        self.parse_file_inner(
            path,
            source,
            source_hash,
            cross_file.as_ref(),
            transforms,
            ParseMode::Additive,
        );
        true
    }

    #[must_use]
    pub fn get_file<'a>(&'a self, path: &'a str) -> Option<ParsedFile<'a>> {
        let entry = self.files.get(path)?;
        Some(ParsedFile {
            path,
            atoms: &entry.atoms,
            diagnostics: self
                .parse_attempt_diagnostics
                .get(path)
                .map_or(entry.diagnostics.as_slice(), Vec::as_slice),
            recipes: &self.inline_recipes,
            slot_recipes: &self.inline_slot_recipes,
        })
    }

    /// Latest parsed source for `path`, when the project knows the file.
    /// Used by design-system import scanning so watch updates win over disk.
    #[must_use]
    pub fn file_source(&self, path: &str) -> Option<&str> {
        let source = &self.files.get(path)?.source;
        if source.is_empty() {
            return None;
        }
        Some(source)
    }

    pub fn remove_file(&mut self, path: &str) -> bool {
        self.mark_affected(path, None, false);
        let had_file = self.remove_file_entry(path).is_some();
        let had_parse_attempt = self.parse_attempt_diagnostics.remove(path).is_some();
        let recipes_dropped = self.drop_recipes_for(path);
        if had_file || had_parse_attempt {
            true
        } else {
            // A path can carry recipes without a file entry; only report a
            // change (and trigger a rebuild) when something actually dropped.
            recipes_dropped
        }
    }

    /// Known files whose folded imports changed since the last call. Re-parse
    /// each through the host's transform-aware path, then call again until empty.
    pub fn take_affected_files(&mut self) -> Vec<String> {
        self.dependencies.take_affected()
    }

    /// Known files that folded a value out of `path`, directly or through a re-export.
    #[must_use]
    pub fn importers_of(&self, path: &str) -> Vec<String> {
        self.dependency_key(path)
            .map(|key| self.dependencies.importers_of(&key))
            .unwrap_or_default()
    }

    /// Clears every path's state. Keeps the compiled [`Config`].
    pub fn clear(&mut self) {
        self.files.clear();
        self.parse_attempt_diagnostics.clear();
        self.atoms_cache.clear();
        self.atom_counts.clear();
        self.utility_styles_cache.clear();
        self.utility_styles_counts.clear();
        self.encoded_recipes_cache.clear();
        self.invalidate_stylesheet_snapshots();
        self.inline_recipes.clear();
        self.inline_slot_recipes.clear();
        self.inline_recipe_spans.clear();
        self.inline_slot_recipe_spans.clear();
        self.view_transitions.clear();
        self.view_transition_spans.clear();
        self.position_try.clear();
        self.position_try_spans.clear();
        self.inline_keyframes.clear();
        self.inline_keyframe_spans.clear();
        self.hydrated_recipes.clear();
        self.hydrated_recipe_order.clear();
        self.hydrated_view_transitions.clear();
        self.hydrated_view_transition_order.clear();
        self.hydrated_position_try.clear();
        self.hydrated_position_try_order.clear();
        self.hydrated_keyframes.clear();
        self.hydrated_keyframes_order.clear();
        self.dependencies.clear();
        if let Some(resolver) = self.system.extractor_config().cross_file.as_ref() {
            resolver.clear_resolution_cache();
        }
    }

    /// Forces the next `parse_file` for any path to recompute, even if its
    /// source text is unchanged. Call when external transform callbacks change.
    /// Also clears callback-derived config styles and static recipe snapshots.
    pub fn bump_parse_epoch(&mut self) {
        self.parse_epoch = self.parse_epoch.wrapping_add(1);
        self.config_utility_styles_cache = None;
        self.static_encoded_recipes_snapshot_cache = None;
    }

    fn drop_file_state(&mut self, path: &str) {
        self.parse_attempt_diagnostics.remove(path);
        self.remove_file_entry(path);
        self.drop_recipes_for(path);
    }

    /// Stores a recipe snapshot hydrated from build info, keyed by source
    /// library name; re-hydration replaces. Merged in [`Self::stylesheet_snapshots`].
    pub(crate) fn set_hydrated_recipes(&mut self, name: &str, snapshot: EncodedRecipesSnapshot) {
        self.invalidate_stylesheet_snapshots();
        if snapshot.base.is_empty()
            && snapshot.variants.is_empty()
            && snapshot.compounds.is_empty()
            && snapshot.atomic.is_empty()
        {
            self.hydrated_recipes.remove(name);
            self.hydrated_recipe_order
                .retain(|existing| existing.as_ref() != name);
        } else {
            if !self.hydrated_recipes.contains_key(name) {
                self.hydrated_recipe_order.push(Arc::from(name));
            }
            self.hydrated_recipes.insert(Arc::from(name), snapshot);
        }
    }

    pub(crate) fn set_hydrated_view_transitions(
        &mut self,
        name: &str,
        styles: Vec<ViewTransitionStyle>,
    ) {
        self.invalidate_stylesheet_snapshots();
        if styles.is_empty() {
            self.hydrated_view_transitions.remove(name);
            self.hydrated_view_transition_order
                .retain(|existing| existing.as_ref() != name);
        } else {
            if !self.hydrated_view_transitions.contains_key(name) {
                self.hydrated_view_transition_order.push(Arc::from(name));
            }
            self.hydrated_view_transitions
                .insert(Arc::from(name), styles);
        }
    }

    pub(crate) fn set_hydrated_position_try(&mut self, name: &str, styles: Vec<PositionTryStyle>) {
        self.invalidate_stylesheet_snapshots();
        if styles.is_empty() {
            self.hydrated_position_try.remove(name);
            self.hydrated_position_try_order
                .retain(|existing| existing.as_ref() != name);
        } else {
            if !self.hydrated_position_try.contains_key(name) {
                self.hydrated_position_try_order.push(Arc::from(name));
            }
            self.hydrated_position_try.insert(Arc::from(name), styles);
        }
    }

    pub(crate) fn set_hydrated_keyframes(&mut self, name: &str, keyframes: Vec<InlineKeyframe>) {
        self.invalidate_stylesheet_snapshots();
        if keyframes.is_empty() {
            self.hydrated_keyframes.remove(name);
            self.hydrated_keyframes_order
                .retain(|existing| existing.as_ref() != name);
        } else {
            if !self.hydrated_keyframes.contains_key(name) {
                self.hydrated_keyframes_order.push(Arc::from(name));
            }
            self.hydrated_keyframes.insert(Arc::from(name), keyframes);
        }
    }

    /// Affected files keep their own source, so `cacheable` is dropped to get
    /// past the unchanged-source short-circuit.
    fn mark_affected(&mut self, path: &str, source_hash: Option<u64>, retry_unresolved: bool) {
        let affected = self
            .dependency_key(path)
            .map(|key| self.dependencies.changed_importers(&key, path, source_hash))
            .unwrap_or_default();

        self.queue_affected(affected);
        if retry_unresolved {
            self.retry_requests_waiting_on(path);
        }
    }

    fn retry_requests_waiting_on(&mut self, created: &str) {
        if !self.dependencies.has_unresolved() {
            return;
        }

        let Some(resolver) = self.system.extractor_config().cross_file.as_ref() else {
            return;
        };

        let waiting = self.requests_waiting_on(resolver, created);
        if waiting.is_empty() {
            return;
        }

        resolver.clear_resolution_cache();

        let mut affected = FxHashSet::default();
        for (request, probe) in waiting {
            match resolver.retry(&probe) {
                RetryOutcome::Resolved => {
                    affected.extend(self.dependencies.importers_waiting_on(&request));
                }
                RetryOutcome::StillMissing(paths) => {
                    self.dependencies.set_missing_paths(&request, paths);
                }
            }
        }

        self.queue_affected(affected);
    }

    fn requests_waiting_on(
        &self,
        resolver: &CrossFileResolver,
        created: &str,
    ) -> Vec<(ResolutionRequest, UnresolvedCrossFileDependency)> {
        let host_path = to_forward_slash(Path::new(created));
        let waiting = self.dependencies.requests_waiting_on(&host_path);
        if !waiting.is_empty() {
            return waiting;
        }

        // Imports behind a re-export are probed from the resolver's realpath form.
        let created = Path::new(created);
        let realpath = created
            .parent()
            .zip(created.file_name())
            .and_then(|(dir, name)| Some(resolver.dependency_key(dir)?.join(name)));

        match realpath.map(|path| to_forward_slash(&path)) {
            Some(realpath) if realpath != host_path => {
                self.dependencies.requests_waiting_on(&realpath)
            }
            _ => waiting,
        }
    }

    fn queue_affected(&mut self, affected: FxHashSet<Arc<str>>) {
        for importer in affected {
            if let Some(entry) = self.files.get_mut(importer.as_ref()) {
                entry.cacheable = false;
            }
            self.dependencies.queue(importer);
        }
    }

    /// Host paths may differ from the resolver's realpath form (`/var` vs `/private/var`).
    fn dependency_key(&self, path: &str) -> Option<String> {
        if !self.dependencies.has_importers() {
            return None;
        }
        if self.dependencies.contains_dependency(path) {
            return Some(path.to_owned());
        }
        let resolver = self.system.extractor_config().cross_file.as_ref()?;
        let key = resolver.dependency_key(Path::new(path))?;
        Some(key.to_string_lossy().into_owned())
    }

    fn add_file_state(
        &mut self,
        path: Arc<str>,
        entry: FileEntry,
        resolved_dependencies: &[CrossFileDependency],
        unresolved_dependencies: &[UnresolvedCrossFileDependency],
    ) {
        let import_resolved_on_retry =
            self.replace_dependencies(&path, resolved_dependencies, unresolved_dependencies);
        self.invalidate_stylesheet_snapshots();
        for atom in &entry.atoms {
            let atoms_cache = &mut self.atoms_cache;
            refcount_add(&mut self.atom_counts, atom, || {
                atoms_cache.insert(atom.clone());
            });
        }
        for (key, styles) in &entry.utility_styles {
            refcount_add(&mut self.utility_styles_counts, key, || {});
            self.utility_styles_cache
                .insert(key.clone(), styles.clone());
        }
        self.encoded_recipes_cache.add_from(&entry.encoded_recipes);
        self.files.insert(Arc::clone(&path), entry);

        if import_resolved_on_retry {
            self.queue_affected(FxHashSet::from_iter([path]));
        }
    }

    fn replace_dependencies(
        &mut self,
        path: &Arc<str>,
        resolved: &[CrossFileDependency],
        unresolved: &[UnresolvedCrossFileDependency],
    ) -> bool {
        let cross_file = self.system.extractor_config().cross_file.as_ref();

        self.dependencies
            .replace_file(path, resolved, unresolved, |dependency| {
                cross_file.map_or(RetryOutcome::StillMissing(Vec::new()), |resolver| {
                    resolver.retry(dependency)
                })
            })
    }

    fn add_file_state_additive(
        &mut self,
        path: Arc<str>,
        entry: FileEntry,
        resolved_dependencies: &[CrossFileDependency],
        unresolved_dependencies: &[UnresolvedCrossFileDependency],
    ) {
        if !self.files.contains_key(&path) {
            self.add_file_state(path, entry, resolved_dependencies, unresolved_dependencies);
            return;
        }

        let import_resolved_on_retry =
            self.replace_dependencies(&path, resolved_dependencies, unresolved_dependencies);
        self.invalidate_stylesheet_snapshots();
        let mut missing_atoms = Vec::new();
        let mut missing_utility_styles = Vec::new();
        let missing_recipes = {
            let existing = self
                .files
                .get_mut(&path)
                .expect("file presence checked before mutation");
            for atom in &entry.atoms {
                if existing.atoms.insert(atom.clone()) {
                    missing_atoms.push(atom.clone());
                }
            }
            for (key, styles) in &entry.utility_styles {
                if !existing.utility_styles.contains_key(key) {
                    existing.utility_styles.insert(key.clone(), styles.clone());
                    missing_utility_styles.push((key.clone(), styles.clone()));
                }
            }
            let missing_recipes = existing
                .encoded_recipes
                .extend_missing_from(&entry.encoded_recipes);
            existing.source = entry.source;
            existing.source_hash = entry.source_hash;
            existing.parse_epoch = entry.parse_epoch;
            existing.cacheable = entry.cacheable;
            existing.token_refs = entry.token_refs;
            existing.exports = entry.exports;
            existing.diagnostics = entry.diagnostics;
            existing.report = entry.report;
            missing_recipes
        };

        for atom in &missing_atoms {
            let atoms_cache = &mut self.atoms_cache;
            refcount_add(&mut self.atom_counts, atom, || {
                atoms_cache.insert(atom.clone());
            });
        }

        for (key, styles) in missing_utility_styles {
            let counts_key = key.clone();
            let utility_styles_cache = &mut self.utility_styles_cache;
            refcount_add(&mut self.utility_styles_counts, &counts_key, || {
                utility_styles_cache.insert(key, styles);
            });
        }

        self.encoded_recipes_cache.add_from(&missing_recipes);

        if import_resolved_on_retry {
            self.queue_affected(FxHashSet::from_iter([path]));
        }
    }

    fn remove_file_entry(&mut self, path: &str) -> Option<FileEntry> {
        self.dependencies.remove_file(path);
        let entry = self.files.remove(path)?;
        self.invalidate_stylesheet_snapshots();
        for atom in &entry.atoms {
            let atoms_cache = &mut self.atoms_cache;
            refcount_remove(&mut self.atom_counts, atom, || {
                atoms_cache.remove(atom);
            });
        }
        for key in entry.utility_styles.keys() {
            let utility_styles_cache = &mut self.utility_styles_cache;
            refcount_remove(&mut self.utility_styles_counts, key, || {
                utility_styles_cache.remove(key);
            });
        }
        self.encoded_recipes_cache
            .remove_from(&entry.encoded_recipes);
        Some(entry)
    }

    fn invalidate_stylesheet_snapshots(&mut self) {
        self.atoms_snapshot_cache = None;
        self.encoded_recipes_snapshot_cache = None;
        self.token_refs_snapshot_cache = None;
        self.merged_utility_styles_snapshot_cache = None;
        self.view_transitions_snapshot_cache = None;
        self.position_try_snapshot_cache = None;
        self.inline_keyframes_snapshot_cache = None;
    }

    fn drop_recipes_for(&mut self, path: &str) -> bool {
        let before = self.inline_recipes.len()
            + self.inline_slot_recipes.len()
            + self.view_transitions.len()
            + self.position_try.len()
            + self.inline_keyframes.len();
        if let Some((file, spans)) = self.inline_recipe_spans.remove_entry(path) {
            for span_start in spans {
                self.inline_recipes.remove(&RecipeKey {
                    file: Arc::clone(&file),
                    span_start,
                });
            }
        }
        if let Some((file, spans)) = self.inline_slot_recipe_spans.remove_entry(path) {
            for span_start in spans {
                self.inline_slot_recipes.remove(&RecipeKey {
                    file: Arc::clone(&file),
                    span_start,
                });
            }
        }
        if let Some((file, spans)) = self.view_transition_spans.remove_entry(path) {
            for span_start in spans {
                self.view_transitions.remove(&RecipeKey {
                    file: Arc::clone(&file),
                    span_start,
                });
            }
        }
        if let Some((file, spans)) = self.position_try_spans.remove_entry(path) {
            for span_start in spans {
                self.position_try.remove(&RecipeKey {
                    file: Arc::clone(&file),
                    span_start,
                });
            }
        }
        if let Some((file, spans)) = self.inline_keyframe_spans.remove_entry(path) {
            for span_start in spans {
                self.inline_keyframes.remove(&RecipeKey {
                    file: Arc::clone(&file),
                    span_start,
                });
            }
        }
        before
            != self.inline_recipes.len()
                + self.inline_slot_recipes.len()
                + self.view_transitions.len()
                + self.position_try.len()
                + self.inline_keyframes.len()
    }

    #[must_use]
    pub fn atoms(&self) -> &FxHashSet<Atom> {
        &self.atoms_cache
    }

    #[must_use]
    pub fn resolve_utility_value(
        &self,
        prop: &str,
        value: &Literal,
    ) -> Option<ResolvedUtilityValue> {
        self.system
            .utility()
            .and_then(|utility| utility.resolve_utility_value(prop, value))
    }

    #[must_use]
    pub fn encoded_recipes(&self) -> &EncodedRecipes {
        self.encoded_recipes_cache.view()
    }

    #[must_use]
    pub fn static_pattern_atoms(
        &self,
        user_config: &UserConfig,
        pattern_transform: Option<&mut PatternTransformFn<'_>>,
    ) -> (Vec<Atom>, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let atoms =
            self.system
                .static_pattern_atoms(user_config, pattern_transform, &mut diagnostics);
        (atoms, diagnostics)
    }

    #[must_use]
    #[allow(
        clippy::missing_panics_doc,
        reason = "snapshot caches are populated immediately above the expects"
    )]
    pub fn stylesheet_snapshots(
        &mut self,
        user_config: &UserConfig,
    ) -> ProjectStylesheetSnapshots<'_> {
        self.stylesheet_snapshots_inner(user_config, None)
    }

    pub fn stylesheet_snapshots_with_utility_transform(
        &mut self,
        user_config: &UserConfig,
        utility_transform: &mut UtilityTransformFn<'_>,
        static_pattern_atoms: &[Atom],
    ) -> ProjectStylesheetSnapshots<'_> {
        self.stylesheet_snapshots_inner(
            user_config,
            Some((utility_transform, static_pattern_atoms)),
        )
    }

    fn stylesheet_snapshots_inner(
        &mut self,
        user_config: &UserConfig,
        transform_input: Option<(&mut UtilityTransformFn<'_>, &[Atom])>,
    ) -> ProjectStylesheetSnapshots<'_> {
        let (mut utility_transform, static_pattern_atoms) = match transform_input {
            Some((transform, atoms)) => (Some(transform), atoms),
            None => (None, &[][..]),
        };
        self.refresh_atoms_snapshot();
        self.refresh_encoded_recipes_snapshot();
        self.refresh_token_refs_snapshot();
        self.refresh_static_encoded_recipes_snapshot(user_config, utility_transform.as_deref_mut());
        self.refresh_config_utility_styles(
            user_config,
            utility_transform.as_deref_mut(),
            static_pattern_atoms,
        );
        let (hydrated_styles, hydrated_diagnostics) =
            self.collect_hydrated_utility_styles(utility_transform);
        let use_merged_utility_styles = self.prepare_snapshot_utility_styles(&hydrated_styles);
        self.refresh_view_transitions_snapshot();
        self.refresh_position_try_snapshot();
        self.refresh_inline_keyframes_snapshot();

        let mut diagnostics = self
            .static_encoded_recipes_snapshot_cache
            .as_ref()
            .map_or_else(Vec::new, |(_, _, _, diagnostics)| diagnostics.clone());
        if let Some(config_styles) = &self.config_utility_styles_cache {
            diagnostics.extend(config_styles.diagnostics.iter().cloned());
        }
        diagnostics.extend(hydrated_diagnostics);
        diagnostics.extend(self.collect_unregistered_hydrated_utility_diagnostics());

        ProjectStylesheetSnapshots {
            atoms: self
                .atoms_snapshot_cache
                .as_deref()
                .expect("atom snapshot was initialized"),
            encoded_recipes: self
                .encoded_recipes_snapshot_cache
                .as_ref()
                .expect("encoded recipe snapshot was initialized"),
            static_encoded_recipes: self
                .static_encoded_recipes_snapshot_cache
                .as_ref()
                .map(|(_, _, snapshot, _)| snapshot)
                .expect("static recipe snapshot was initialized"),
            token_refs: self
                .token_refs_snapshot_cache
                .as_deref()
                .expect("token refs snapshot was initialized"),
            utility_styles: if use_merged_utility_styles {
                self.merged_utility_styles_snapshot_cache
                    .as_ref()
                    .expect("merged utility styles prepared")
            } else {
                &self.utility_styles_cache
            },
            view_transitions: self
                .view_transitions_snapshot_cache
                .as_deref()
                .expect("view transition snapshot was initialized"),
            position_try: self
                .position_try_snapshot_cache
                .as_deref()
                .expect("position try snapshot was initialized"),
            inline_keyframes: self
                .inline_keyframes_snapshot_cache
                .as_deref()
                .expect("inline keyframes snapshot was initialized"),
            diagnostics,
        }
    }

    fn refresh_atoms_snapshot(&mut self) {
        if self.atoms_snapshot_cache.is_some() {
            return;
        }
        let mut atoms = self.atoms_cache.iter().cloned().collect::<Vec<_>>();
        atoms.sort_by(compare_atoms_by_emit_order);
        self.atoms_snapshot_cache = Some(atoms);
    }

    fn refresh_encoded_recipes_snapshot(&mut self) {
        if self.encoded_recipes_snapshot_cache.is_some() {
            return;
        }
        let local = self.encoded_recipes_cache.view().snapshot();
        let mut snapshot = EncodedRecipesSnapshot {
            base: Vec::new(),
            variants: Vec::new(),
            compounds: Vec::new(),
            atomic: Vec::new(),
        };
        for name in &self.hydrated_recipe_order {
            let Some(hydrated) = self.hydrated_recipes.get(name) else {
                continue;
            };
            snapshot.base.extend(hydrated.base.iter().cloned());
            snapshot.variants.extend(hydrated.variants.iter().cloned());
            snapshot
                .compounds
                .extend(hydrated.compounds.iter().cloned());
            snapshot.atomic.extend(hydrated.atomic.iter().cloned());
        }
        snapshot.base.extend(local.base);
        snapshot.variants.extend(local.variants);
        snapshot.compounds.extend(local.compounds);
        snapshot.atomic.extend(local.atomic);
        if !self.hydrated_recipe_order.is_empty() {
            snapshot.retain_last_identical_groups();
        }
        self.encoded_recipes_snapshot_cache = Some(snapshot);
    }

    fn refresh_token_refs_snapshot(&mut self) {
        if self.token_refs_snapshot_cache.is_some() {
            return;
        }
        let mut token_refs = self
            .files
            .values()
            .flat_map(|entry| entry.token_refs.iter().cloned())
            .collect::<Vec<_>>();
        token_refs.sort();
        token_refs.dedup();
        self.token_refs_snapshot_cache = Some(token_refs);
    }

    fn refresh_static_encoded_recipes_snapshot(
        &mut self,
        user_config: &UserConfig,
        mut utility_transform: Option<&mut UtilityTransformFn<'_>>,
    ) {
        let static_cache_matches = self
            .static_encoded_recipes_snapshot_cache
            .as_ref()
            .is_some_and(|(static_css, transformed, _, diagnostics)| {
                static_css == &user_config.static_css
                    && *transformed == utility_transform.is_some()
                    && diagnostics.is_empty()
            });
        if static_cache_matches {
            return;
        }
        let mut encoded = EncodedRecipes::default();
        self.system
            .process_static_recipe_css(&mut encoded, user_config);
        let mut diagnostics = Vec::new();
        if let Some(transform) = utility_transform.as_deref_mut() {
            encoded.transform_utilities(
                self.system.utility(),
                self.system.conditions(),
                self.system.breakpoints(),
                transform,
                &mut diagnostics,
            );
        }
        self.static_encoded_recipes_snapshot_cache = Some((
            user_config.static_css.clone(),
            utility_transform.is_some(),
            encoded.snapshot(),
            diagnostics,
        ));
    }

    fn refresh_view_transitions_snapshot(&mut self) {
        if self.view_transitions_snapshot_cache.is_some() {
            return;
        }
        let mut by_class = BTreeMap::<String, ViewTransitionStyle>::new();
        for name in &self.hydrated_view_transition_order {
            let Some(styles) = self.hydrated_view_transitions.get(name) else {
                continue;
            };
            for style in styles {
                by_class
                    .entry(style.class_name.clone())
                    .or_insert_with(|| style.clone());
            }
        }
        for style in self.view_transitions.values().flatten() {
            by_class
                .entry(style.class_name.clone())
                .or_insert_with(|| style.clone());
        }
        self.view_transitions_snapshot_cache = Some(by_class.into_values().collect());
    }

    fn refresh_position_try_snapshot(&mut self) {
        if self.position_try_snapshot_cache.is_some() {
            return;
        }
        let mut by_ident = BTreeMap::<String, PositionTryStyle>::new();
        for name in &self.hydrated_position_try_order {
            let Some(styles) = self.hydrated_position_try.get(name) else {
                continue;
            };
            for style in styles {
                by_ident
                    .entry(style.ident.clone())
                    .or_insert_with(|| style.clone());
            }
        }
        for style in self.position_try.values().flatten() {
            by_ident
                .entry(style.ident.clone())
                .or_insert_with(|| style.clone());
        }
        self.position_try_snapshot_cache = Some(by_ident.into_values().collect());
    }

    fn refresh_inline_keyframes_snapshot(&mut self) {
        if self.inline_keyframes_snapshot_cache.is_some() {
            return;
        }
        let mut by_name = BTreeMap::<String, InlineKeyframe>::new();
        for name in &self.hydrated_keyframes_order {
            let Some(keyframes) = self.hydrated_keyframes.get(name) else {
                continue;
            };
            for keyframe in keyframes {
                by_name
                    .entry(keyframe.name.clone())
                    .or_insert_with(|| keyframe.clone());
            }
        }
        for keyframe in self.inline_keyframes.values().flatten() {
            by_name
                .entry(keyframe.name.clone())
                .or_insert_with(|| keyframe.clone());
        }
        self.inline_keyframes_snapshot_cache = Some(by_name.into_values().collect());
    }

    /// Recomputes `config_utility_styles_cache` when the transform, `staticCss`, or static pattern atoms change.
    fn refresh_config_utility_styles(
        &mut self,
        user_config: &UserConfig,
        mut utility_transform: Option<&mut UtilityTransformFn<'_>>,
        static_pattern_atoms: &[Atom],
    ) {
        let cache_matches = self
            .config_utility_styles_cache
            .as_ref()
            .is_some_and(|cached| {
                cached.transformed == utility_transform.is_some()
                    && cached.diagnostics.is_empty()
                    && cached.static_css == user_config.static_css
                    && cached.static_pattern_atoms == static_pattern_atoms
            });
        if cache_matches {
            return;
        }
        let mut overrides = FxHashMap::default();
        let mut diagnostics = Vec::new();
        if let Some(transform) = utility_transform.as_deref_mut() {
            let theme = &user_config.theme;
            self.collect_style_object_overrides(
                &user_config.global_css,
                transform,
                &mut overrides,
                &mut diagnostics,
            );
            self.collect_composition_overrides(
                &theme.text_styles,
                transform,
                &mut overrides,
                &mut diagnostics,
            );
            self.collect_composition_overrides(
                &theme.layer_styles,
                transform,
                &mut overrides,
                &mut diagnostics,
            );
            self.collect_composition_overrides(
                &theme.animation_styles,
                transform,
                &mut overrides,
                &mut diagnostics,
            );
            self.collect_static_css_overrides(
                &user_config.static_css,
                transform,
                &mut overrides,
                &mut diagnostics,
            );
            for atom in static_pattern_atoms {
                self.transform_style_value(
                    atom.prop(),
                    atom.value().clone(),
                    transform,
                    &mut overrides,
                    &mut diagnostics,
                );
            }
        }
        self.config_utility_styles_cache = Some(ConfigUtilityStyles {
            transformed: utility_transform.is_some(),
            static_css: user_config.static_css.clone(),
            static_pattern_atoms: static_pattern_atoms.to_vec(),
            overrides,
            diagnostics,
        });
    }

    fn collect_static_css_overrides(
        &self,
        static_css: &serde_json::Value,
        transform: &mut UtilityTransformFn<'_>,
        out: &mut FxHashMap<UtilityStyleKey, Literal>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(rules) = static_css.get("css").and_then(serde_json::Value::as_array) else {
            return;
        };
        let Some(utility) = self.system.utility() else {
            return;
        };
        for rule in rules {
            for (property, values) in pandacss_config::static_css_rule_properties(rule) {
                if !self.is_transform_utility(property) {
                    continue;
                }
                let values = match values {
                    serde_json::Value::Array(items) => items.as_slice(),
                    value => std::slice::from_ref(value),
                };
                for value in values {
                    if value.as_str() == Some("*") {
                        for key in utility.property_keys(property) {
                            let key = serde_json::Value::String(key);
                            self.transform_style_leaf(property, &key, transform, out, diagnostics);
                        }
                    } else {
                        self.transform_style_leaf(property, value, transform, out, diagnostics);
                    }
                }
            }
        }
    }

    /// Walks a composition config (`{ name: { value: styleObject } }`, nestable),
    /// running the transform over each `value` style object's leaf declarations.
    fn collect_composition_overrides(
        &self,
        value: &serde_json::Value,
        transform: &mut UtilityTransformFn<'_>,
        out: &mut FxHashMap<UtilityStyleKey, Literal>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let serde_json::Value::Object(entries) = value else {
            return;
        };
        for (key, child) in entries {
            if key == "value" {
                self.collect_style_object_overrides(child, transform, out, diagnostics);
            } else {
                self.collect_composition_overrides(child, transform, out, diagnostics);
            }
        }
    }

    /// Merges config-authored overrides into `utility_styles_cache`; returns
    /// `false` (use the cache directly) when there are none.
    fn prepare_snapshot_utility_styles(
        &mut self,
        hydrated: &FxHashMap<UtilityStyleKey, Literal>,
    ) -> bool {
        let has_config_overrides = self
            .config_utility_styles_cache
            .as_ref()
            .is_some_and(|config_styles| !config_styles.overrides.is_empty());
        if !has_config_overrides && hydrated.is_empty() {
            self.merged_utility_styles_snapshot_cache = None;
            return false;
        }

        let mut merged = self.utility_styles_cache.clone();
        if let Some(config_styles) = &self.config_utility_styles_cache {
            for (key, styles) in &config_styles.overrides {
                merged.entry(key.clone()).or_insert_with(|| styles.clone());
            }
        }
        for (key, styles) in hydrated {
            merged.entry(key.clone()).or_insert_with(|| styles.clone());
        }
        self.merged_utility_styles_snapshot_cache = Some(merged);
        true
    }

    /// Runs the utility transform over every leaf declaration in a config-authored
    /// style object, which never flows through the file-atom transform pass.
    fn collect_style_object_overrides(
        &self,
        value: &serde_json::Value,
        transform: &mut UtilityTransformFn<'_>,
        out: &mut FxHashMap<UtilityStyleKey, Literal>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let serde_json::Value::Object(entries) = value else {
            return;
        };
        for (key, child) in entries {
            self.collect_style_entry_overrides(key, child, transform, out, diagnostics);
        }
    }

    fn collect_style_entry_overrides(
        &self,
        key: &str,
        value: &serde_json::Value,
        transform: &mut UtilityTransformFn<'_>,
        out: &mut FxHashMap<UtilityStyleKey, Literal>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        match value {
            // An object under a transform utility is condition→value pairs
            // (`shadowColor: { _hover: 'red' }`), so descend keeping `key`;
            // otherwise it's a nested selector/condition scope.
            serde_json::Value::Object(entries) => {
                if self.is_transform_utility(key) {
                    for (_condition, child) in entries {
                        self.collect_style_entry_overrides(key, child, transform, out, diagnostics);
                    }
                } else {
                    self.collect_style_object_overrides(value, transform, out, diagnostics);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    self.collect_style_entry_overrides(key, item, transform, out, diagnostics);
                }
            }
            serde_json::Value::String(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::Bool(_) => {
                self.transform_style_leaf(key, value, transform, out, diagnostics);
            }
            serde_json::Value::Null => {}
        }
    }

    /// Hydrated atoms are injected straight into a synthetic file entry, so they
    /// never pass through the parse-time transform. The consumer holds the
    /// library's callback — its preset ships the utility definition — so the
    /// styles are recomputed here rather than shipped in build info.
    fn collect_hydrated_utility_styles(
        &self,
        utility_transform: Option<&mut UtilityTransformFn<'_>>,
    ) -> (FxHashMap<UtilityStyleKey, Literal>, Vec<Diagnostic>) {
        let mut overrides = FxHashMap::default();
        let mut diagnostics = Vec::new();

        let (Some(transform), Some(utility)) = (utility_transform, self.system.utility()) else {
            return (overrides, diagnostics);
        };

        for (prop, value) in self.hydrated_transform_keys(utility) {
            let resolved = resolved_atom_value(Some(utility), &prop, &value);
            match transform(&prop, &resolved, &value) {
                Ok(Some(styles)) => {
                    overrides.insert((prop, value), styles);
                }
                Ok(_) => {}
                Err(diagnostic) => diagnostics.push(with_callback_target(
                    diagnostic,
                    "utility",
                    &prop,
                    Some(&atom_value_summary(&value)),
                )),
            }
        }

        (overrides, diagnostics)
    }

    fn collect_unregistered_hydrated_utility_diagnostics(&self) -> Vec<Diagnostic> {
        let utility = self.system.utility();
        let mut seen: FxHashSet<(&str, &str)> = FxHashSet::default();
        let mut diagnostics = Vec::new();
        for (path, entry) in &self.files {
            let Some(name) = path.strip_prefix(crate::build_info::HYDRATED_FILE_PREFIX) else {
                continue;
            };
            for atom in &entry.atoms {
                let prop = atom.prop();
                if utility.is_some_and(|utility| utility.is_known(prop)) || is_css_property(prop) {
                    continue;
                }
                if !seen.insert((name, prop)) {
                    continue;
                }
                diagnostics.push(Diagnostic::warning(
                    diagnostic_codes::DESIGN_SYSTEM_UTILITY_UNREGISTERED,
                    format!(
                        "design system \"{name}\" uses \"{prop}\", which this project's config has no utility for, so its rule emits as \"{}\". Merge \"{name}\"'s preset so \"{prop}\" resolves.",
                        hyphenate_property(prop)
                    ),
                ));
            }
        }
        diagnostics
    }

    /// Distinct keys from hydrated atoms whose utility declares a JS transform
    /// and that no parsed file already covers. One entry per key, however many
    /// conditions reference it.
    fn hydrated_transform_keys(&self, utility: &Utility) -> FxHashSet<UtilityStyleKey> {
        let mut pending = FxHashSet::default();
        for (path, entry) in &self.files {
            if !path.starts_with(crate::build_info::HYDRATED_FILE_PREFIX) {
                continue;
            }
            for atom in &entry.atoms {
                let canonical = utility.resolve_shorthand(atom.prop());
                if utility.callback_transform_id(canonical).is_none() {
                    continue;
                }
                let key: UtilityStyleKey = (Box::from(canonical), atom.value().clone());
                if !self.utility_styles_cache.contains_key(&key) {
                    pending.insert(key);
                }
            }
        }
        pending
    }

    fn is_transform_utility(&self, key: &str) -> bool {
        self.system.utility().is_some_and(|utility| {
            utility
                .callback_transform_id(utility.resolve_shorthand(key))
                .is_some()
        })
    }

    fn transform_style_leaf(
        &self,
        key: &str,
        value: &serde_json::Value,
        transform: &mut UtilityTransformFn<'_>,
        out: &mut FxHashMap<UtilityStyleKey, Literal>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if let Some(original) = json_scalar_to_atom_value(value) {
            self.transform_style_value(key, original, transform, out, diagnostics);
        }
    }

    fn transform_style_value(
        &self,
        key: &str,
        original: AtomValue,
        transform: &mut UtilityTransformFn<'_>,
        out: &mut FxHashMap<UtilityStyleKey, Literal>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(utility) = self.system.utility() else {
            return;
        };
        let canonical = utility.resolve_shorthand(key);
        if utility.callback_transform_id(canonical).is_none() {
            return;
        }
        let resolved = resolved_atom_value(Some(utility), canonical, &original);
        match transform(canonical, &resolved, &original) {
            // A `{}` result is kept so the emitter writes nothing for it.
            Ok(Some(styles)) => {
                out.insert((Box::from(canonical), original), styles);
            }
            Ok(_) => {}
            Err(diagnostic) => diagnostics.push(with_callback_target(
                diagnostic,
                "utility",
                canonical,
                Some(&atom_value_summary(&original)),
            )),
        }
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.config_diagnostics
    }

    #[must_use]
    pub fn file_diagnostics(&self) -> Vec<&Diagnostic> {
        let mut paths = self
            .files
            .keys()
            .chain(self.parse_attempt_diagnostics.keys())
            .collect::<Vec<_>>();
        paths.sort_unstable();
        paths.dedup();
        paths
            .into_iter()
            .flat_map(|path| {
                self.parse_attempt_diagnostics.get(path).map_or_else(
                    || {
                        self.files
                            .get(path)
                            .map_or([].as_slice(), |entry| entry.diagnostics.as_slice())
                    },
                    Vec::as_slice,
                )
            })
            .collect()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
            && self.parse_attempt_diagnostics.is_empty()
            && self.atoms_cache.is_empty()
            && self.encoded_recipes_cache.is_empty()
            && self.config_recipes.is_empty()
            && self.config_slot_recipes.is_empty()
            && self.inline_recipes.is_empty()
            && self.inline_slot_recipes.is_empty()
            && self.inline_recipe_spans.is_empty()
            && self.inline_slot_recipe_spans.is_empty()
            && self.view_transitions.is_empty()
            && self.position_try.is_empty()
            && self.inline_keyframes.is_empty()
            && self.inline_keyframe_spans.is_empty()
            && self.view_transition_spans.is_empty()
            && self.hydrated_recipes.is_empty()
            && self.hydrated_view_transitions.is_empty()
            && self.hydrated_position_try.is_empty()
            && self.hydrated_keyframes.is_empty()
    }

    /// Every `cva()` recipe, keyed by `(file, span_start)`. Stable order
    /// (`BTreeMap`).
    pub fn recipes(&self) -> impl Iterator<Item = (&str, u32, &Recipe)> + '_ {
        self.config_recipes
            .iter()
            .chain(self.inline_recipes.iter())
            .map(|(k, v)| (k.file.as_ref(), k.span_start, v))
    }

    pub fn slot_recipes(&self) -> impl Iterator<Item = (&str, u32, &SlotRecipe)> + '_ {
        self.config_slot_recipes
            .iter()
            .chain(self.inline_slot_recipes.iter())
            .map(|(k, v)| (k.file.as_ref(), k.span_start, v))
    }

    /// `(path, source_hash)` per known file, sorted by path. Hash is
    /// the same one the re-parse short-circuit uses.
    #[must_use]
    pub fn file_manifest(&self) -> Vec<(Arc<str>, u64)> {
        let mut entries: Vec<(Arc<str>, u64)> = self
            .files
            .iter()
            .map(|(path, entry)| (Arc::clone(path), entry.source_hash))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    }

    /// Cheap aggregate counts (no recompute). `remove_file` decrements
    /// `files_processed`; re-parsing the same path doesn't double-count it.
    #[must_use]
    pub fn summary(&self) -> ProjectSummary {
        ProjectSummary {
            files_processed: self.files.len(),
            atom_count: self.atoms_cache.len(),
            recipe_count: self.config_recipes.len() + self.inline_recipes.len(),
            slot_recipe_count: self.config_slot_recipes.len() + self.inline_slot_recipes.len(),
        }
    }

    #[must_use]
    pub fn system(&self) -> &System {
        &self.system
    }

    /// Engine-owned fingerprint of the resolved config's output-affecting fields,
    /// stamped into [`BuildInfo`] as `configFingerprint`.
    #[must_use]
    pub fn config_fingerprint(&self) -> &str {
        self.system.config_fingerprint()
    }
}

/// Mirrors the emitter's `value_to_atom_value` so override keys match at lookup.
struct ConfigUtilityStyles {
    transformed: bool,
    static_css: serde_json::Value,
    static_pattern_atoms: Vec<Atom>,
    overrides: FxHashMap<UtilityStyleKey, Literal>,
    diagnostics: Vec<Diagnostic>,
}

fn json_scalar_to_atom_value(value: &serde_json::Value) -> Option<AtomValue> {
    match value {
        serde_json::Value::String(value) => Some(AtomValue::String(value.clone().into_boxed_str())),
        serde_json::Value::Number(value) => Some(AtomValue::Number(
            value
                .as_f64()
                .map_or_else(|| value.to_string(), pandacss_shared::number_to_js_string)
                .into_boxed_str(),
        )),
        serde_json::Value::Bool(value) => Some(AtomValue::Bool(*value)),
        _ => None,
    }
}

enum JsxFactoryStaticStyle<'a> {
    Style(&'a Literal),
    Recipe(&'a Literal),
}

fn default_props_from_options(options: Option<&Literal>) -> Option<&Literal> {
    literal_entries(options?)?
        .iter()
        .find_map(|(key, value)| (key == "defaultProps").then_some(value))
}

fn jsx_factory_static_style(config: Option<&Literal>) -> Option<JsxFactoryStaticStyle<'_>> {
    let config = config?;
    let Literal::Object(entries) = config else {
        return None;
    };

    let has_recipe_config = entries.iter().any(|(key, _)| {
        matches!(
            key.as_str(),
            "base" | "variants" | "defaultVariants" | "compoundVariants"
        )
    });
    Some(if has_recipe_config {
        JsxFactoryStaticStyle::Recipe(config)
    } else {
        JsxFactoryStaticStyle::Style(config)
    })
}

/// Runs the JS transform per atom without decomposing it. The returned style
/// object is recorded in `overrides` for the emitter to swap in as one class.
fn transform_atoms(
    atoms: FxHashSet<Atom>,
    utility: Option<&Utility>,
    transform: &mut UtilityTransformFn<'_>,
    overrides: &mut FxHashMap<UtilityStyleKey, Literal>,
    diagnostics: &mut Vec<Diagnostic>,
) -> FxHashSet<Atom> {
    let mut out = FxHashSet::default();
    for atom in atoms {
        let resolved = resolved_atom_value(utility, atom.prop(), atom.value());
        match transform(atom.prop(), &resolved, atom.value()) {
            // A `{}` result drops the atom — matches node's behavior.
            Ok(Some(styles)) if is_empty_style_object(&styles) => {}
            Ok(Some(styles)) => {
                overrides.insert((Box::from(atom.prop()), atom.value().clone()), styles);
                out.insert(atom);
            }
            // No transform registered for this prop — keep the atom verbatim.
            Ok(None) => {
                out.insert(atom);
            }
            Err(diagnostic) => {
                diagnostics.push(with_callback_target(
                    diagnostic,
                    "utility",
                    atom.prop(),
                    Some(&atom_value_summary(atom.value())),
                ));
            }
        }
    }
    out
}

fn hash_source(source: &str) -> u64 {
    pandacss_shared::fx_hash(source)
}

/// What flowed through a single `parse_file` call.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseFileReport {
    pub css_calls: usize,
    pub cva_calls: usize,
    pub sva_calls: usize,
    pub jsx_usages: usize,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub files_processed: usize,
    pub atom_count: usize,
    pub recipe_count: usize,
    pub slot_recipe_count: usize,
}

pub use pandacss_encoder::{AtomValue, ConditionMatcher};
pub use pandacss_extractor::{
    Diagnostic, DiagnosticSeverity, Matcher, NameMatcher, SourceLocation, SourceRange, Span,
};
pub use pandacss_recipes::{
    CompoundVariant, SlotCompoundVariant, SlotVariantGroup, SlotVariantOption, VariantGroup,
    VariantOption,
};

/// A transform's output may use shorthands; untransformed props are the user's own.
fn pattern_shorthand_policy(resolved: &PatternStyles) -> ShorthandPolicy {
    if resolved.transformed {
        ShorthandPolicy::Internal
    } else {
        ShorthandPolicy::UserFacing
    }
}
