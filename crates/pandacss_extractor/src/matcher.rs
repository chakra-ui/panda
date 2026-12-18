//! Match scanned imports against the configured import map, tagging each with
//! the Panda [`MatchCategory`] (css / recipe / pattern / jsx / tokens) it
//! belongs to. Ports `ImportMap.match()` from `packages/core/src/import-map.ts`.
//! Also holds the extractor's config types (`Matchers`, `ExtractorConfig`,
//! JSX-extraction settings) consumed downstream.

use crate::{ImportRecord, ImportScanResult, ImportSpecifier, ImportSpecifierKind, Resolver};
use pandacss_literal::Literal;
use pandacss_shared::css_properties::is_css_property;
use regex::{Regex, RegexSet};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Serialize;
use smallvec::SmallVec;
use std::sync::Arc;

pub use pandacss_tokens::TokenDictionary;

/// Panda category a matched import resolves to. Mirrors the JS
/// `ImportMap.matchers` keys in `packages/core/src/import-map.ts`.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MatchCategory {
    Css,
    Recipe,
    Pattern,
    Jsx,
    Tokens,
}

impl MatchCategory {
    /// Categories whose factory exposes a `.raw()` escape hatch (`css.raw`,
    /// `cva.raw`, pattern `.raw`). Tokens and JSX tags don't.
    #[must_use]
    pub(crate) fn supports_raw(self) -> bool {
        matches!(self, Self::Css | Self::Recipe | Self::Pattern)
    }
}

/// Fine-grained classification of a matched JSX usage, carried on
/// [`crate::ExtractedJsx`] so consumers don't re-derive it from config.
/// `Factory` is detected via [`Matchers::jsx_factories`]; `Pattern`/`Recipe`
/// come from [`Matchers::jsx_kinds`]; everything else is `Component`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum JsxKind {
    Factory,
    Pattern,
    Recipe,
    #[default]
    Component,
}

/// `Any` matches anything (recipes/patterns where names are user-defined);
/// `Only(set)` restricts to an allowlist (css → css/cva/sva/viewTransition).
// PERF(port): FxHashSet on short trusted keys like "css" is ~2× faster
// than std::HashSet's SipHash.
#[derive(Debug, Clone)]
pub enum NameMatcher {
    Any,
    Only(FxHashSet<String>),
}

impl Default for NameMatcher {
    /// Empty `Only` so a default-constructed matcher is inert, not
    /// "accept everything".
    fn default() -> Self {
        Self::Only(FxHashSet::default())
    }
}

impl NameMatcher {
    /// `NameMatcher::only(["css", "cva"])` without the `FxHashSet::from`
    /// boilerplate at call sites.
    pub fn only<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::Only(
            names
                .into_iter()
                .map(|name| name.as_ref().to_owned())
                .collect(),
        )
    }

    #[must_use]
    pub fn accepts(&self, name: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Only(set) => set.contains(name),
        }
    }
}

/// One category's matching rule. `modules` is substring-matched against
/// the source import (see [`mod_matches`]).
#[derive(Debug, Clone, Default)]
pub struct Matcher {
    pub modules: Vec<String>,
    pub names: NameMatcher,
}

/// Pre-built matchers for each Panda category. Constructed by the TS
/// bridge from `context.config.importMap` plus JSX/recipe/pattern names.
/// Purely import-matching config — runtime extraction state lives on
/// [`ExtractorConfig`].
#[derive(Debug, Clone, Default)]
pub struct Matchers {
    pub css: Matcher,
    pub recipe: Matcher,
    pub pattern: Matcher,
    pub jsx: Option<Matcher>,
    pub tokens: Matcher,
    /// Resolved JSX factories that accept member-chain tags like
    /// `<styled.div>`. The host/config layer should pass the default
    /// factory explicitly.
    pub jsx_factories: Option<Vec<String>>,
    /// Maps a pattern/recipe JSX name to its [`JsxKind`]. Holds only
    /// patterns (→ `Pattern`) and recipes/slot-recipes (→ `Recipe`);
    /// factories resolve via `jsx_factories` and everything else defaults
    /// to `Component`. Populated by the project/config layer.
    pub jsx_kinds: FxHashMap<String, JsxKind>,
}

impl Matcher {
    #[must_use]
    fn accepts_module(&self, module: &str) -> bool {
        // Substring match by design, like Panda's JS ImportMap: `panda/css`
        // matches both `@my-org/panda/css` and `styled-system/css`.
        self.modules
            .iter()
            .any(|candidate| module.contains(candidate.as_str()))
    }
}

impl Matchers {
    /// True if `module` is a Panda import for any category. The single source of
    /// truth for import matching — shared by extraction and the transform's
    /// dead-import cleanup so the two can't drift (e.g. relative
    /// `../styled-system/css` must match everywhere the bare form does).
    #[must_use]
    pub fn accepts_module(&self, module: &str) -> bool {
        active_categories(self)
            .iter()
            .any(|(_, matcher)| matcher.accepts_module(module))
    }

    /// True if any category declares modules to match against.
    #[must_use]
    pub fn has_module_matchers(&self) -> bool {
        active_categories(self)
            .iter()
            .any(|(_, matcher)| !matcher.modules.is_empty())
    }

    /// True if `record` imports from a Panda module — by raw specifier, or (for
    /// tsconfig `paths` aliases) by the resolved path when a binding is
    /// Panda-named. `resolve` runs only on the alias path.
    #[must_use]
    pub fn record_is_panda_import(
        &self,
        record: &ImportRecord,
        resolve: impl FnOnce(&str) -> Option<String>,
    ) -> bool {
        if self.accepts_module(&record.module) {
            return true;
        }
        has_panda_named_specifier(record, &active_categories(self))
            && resolve(&record.module).is_some_and(|path| self.accepts_module(&path))
    }
}

/// Full extractor configuration: import matchers plus the runtime state
/// the extractor needs (resolved token dictionary, cross-file resolver).
/// Separate from [`Matchers`] so the import-matching config stays small
/// and reusable.
#[derive(Debug)]
pub struct ExtractorConfig {
    pub matchers: Matchers,
    pub jsx: JsxExtractionConfig,
    pub has_jsx_framework: bool,
    /// `"className"` for React/Preact, `"class"` for Solid/Vue.
    pub class_attribute: &'static str,
    /// When `Some`, `token('x.y')` calls fold to the looked-up value.
    pub token_dictionary: Option<Arc<TokenDictionary>>,
    /// Config class-name prefix, threaded into the resolver so
    /// `positionTry(...)` folds to the same dashed-ident the emitter/transform
    /// produce. Empty when no prefix is configured.
    pub class_name_prefix: String,
    /// When `Some`, references to imported `const` exports from local
    /// files are loaded and folded at extraction time. The resolver's
    /// internal cache is shared across every `extract()` call that uses
    /// this config — build once per session and reuse across the batch.
    pub cross_file: Option<crate::CrossFileResolver>,
}

impl ExtractorConfig {
    /// Whether `css` / `*Css` props are extracted where a component is used.
    #[must_use]
    pub(crate) fn extracts_component_css_props(&self) -> bool {
        self.has_jsx_framework && self.jsx.style_props != JsxStyleProps::None
    }
}

/// `css` or a named-part prop like `rootCss`, which takes a style object.
#[must_use]
pub(crate) fn is_css_prop_name(name: &str) -> bool {
    name == "css" || name.ends_with("Css")
}

impl Default for ExtractorConfig {
    fn default() -> Self {
        Self::new(Matchers::default())
    }
}

impl ExtractorConfig {
    #[must_use]
    pub fn new(matchers: Matchers) -> Self {
        Self {
            matchers,
            jsx: JsxExtractionConfig::default(),
            has_jsx_framework: false,
            class_attribute: "className",
            token_dictionary: None,
            class_name_prefix: String::new(),
            cross_file: None,
        }
    }

    #[must_use]
    pub fn with_jsx_framework(mut self, enabled: bool) -> Self {
        self.has_jsx_framework = enabled;
        self
    }

    #[must_use]
    pub fn with_class_attribute(mut self, class_attribute: &'static str) -> Self {
        self.class_attribute = class_attribute;
        self
    }

    #[must_use]
    pub fn with_jsx(mut self, jsx: JsxExtractionConfig) -> Self {
        self.jsx = jsx.with_regex_sets();
        self
    }

    #[must_use]
    pub fn with_token_dictionary(mut self, dictionary: TokenDictionary) -> Self {
        self.token_dictionary = Some(Arc::new(dictionary));
        self
    }

    #[must_use]
    pub fn with_cross_file(mut self, resolver: crate::CrossFileResolver) -> Self {
        self.cross_file = Some(resolver);
        self
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum JsxStyleProps {
    #[default]
    All,
    Minimal,
    None,
}

#[derive(Debug, Clone, Default)]
pub struct JsxExtractionConfig {
    pub style_props: JsxStyleProps,
    pub component_names: FxHashSet<String>,
    pub component_regexes: Vec<Regex>,
    pub component_regex_set: Option<RegexSet>,
    pub component_props: FxHashMap<String, FxHashSet<String>>,
    pub component_regex_props: Vec<(Regex, Arc<FxHashSet<String>>)>,
    pub component_regex_prop_set: Option<RegexSet>,
    pub component_strict: FxHashSet<String>,
    pub component_regex_strict: Vec<Regex>,
    pub component_regex_strict_set: Option<RegexSet>,
    pub component_blocklist: FxHashMap<String, FxHashSet<String>>,
    pub component_regex_blocklist: Vec<(Regex, Arc<FxHashSet<String>>)>,
    pub component_regex_blocklist_set: Option<RegexSet>,
    pub valid_style_props: FxHashSet<String>,
    /// Configured condition names, so props on tags Panda doesn't own keep only style values.
    pub condition_names: FxHashSet<String>,
    /// `jsxMatchTag` rules, in config order. The last match wins.
    pub tag_rules: Vec<JsxTagRule>,
}

#[derive(Debug, Clone)]
pub enum NamePattern {
    Exact(String),
    Regex(Regex),
}

impl NamePattern {
    fn matches(&self, value: &str) -> bool {
        match self {
            Self::Exact(name) => name == value,
            Self::Regex(regex) => regex.is_match(value),
        }
    }
}

#[derive(Debug, Clone)]
pub struct JsxTagRule {
    pub tag: Option<NamePattern>,
    pub from: Option<NamePattern>,
    pub action: JsxTagAction,
}

#[derive(Debug, Clone)]
pub enum JsxTagAction {
    Ignore,
    /// Extract the tag; `Some` keeps only these style props.
    Include(Option<Arc<FxHashSet<String>>>),
}

impl JsxExtractionConfig {
    #[must_use]
    pub fn with_regex_sets(mut self) -> Self {
        self.rebuild_regex_sets();
        self
    }

    pub fn rebuild_regex_sets(&mut self) {
        self.component_regex_set = regex_set_from_regexes(&self.component_regexes);
        self.component_regex_prop_set = regex_set_from_regex_pairs(&self.component_regex_props);
        self.component_regex_strict_set = regex_set_from_regexes(&self.component_regex_strict);
        self.component_regex_blocklist_set =
            regex_set_from_regex_pairs(&self.component_regex_blocklist);
    }

    #[must_use]
    pub fn has_component_matchers(&self) -> bool {
        !self.component_names.is_empty() || !self.component_regexes.is_empty()
    }

    #[must_use]
    pub fn is_component_tag(&self, tag_name: &str) -> bool {
        if self.component_names.contains(tag_name) {
            return true;
        }
        if let Some(regex_set) = &self.component_regex_set {
            return regex_set.is_match(tag_name);
        }
        self.component_regexes
            .iter()
            .any(|regex| regex.is_match(tag_name))
    }

    #[must_use]
    pub fn should_match_tag(&self, tag_name: &str, has_jsx_framework: bool) -> bool {
        self.is_component_tag(tag_name)
            || (has_jsx_framework && is_uppercase_component_tag(tag_name))
    }

    #[must_use]
    pub fn should_extract_prop(&self, tag_name: &str, prop_name: &str) -> bool {
        if self.is_blocklisted_prop(tag_name, prop_name) {
            return false;
        }

        let is_component_prop = self
            .component_props
            .get(tag_name)
            .is_some_and(|props| props.contains(prop_name))
            || self.regex_props_contain(tag_name, prop_name);

        if self.is_strict_component(tag_name) {
            return is_component_prop;
        }

        match self.style_props {
            JsxStyleProps::All => {
                is_component_prop
                    || self.valid_style_props.is_empty()
                    || self.valid_style_props.contains(prop_name)
                    || is_css_property(prop_name)
                    || is_css_prop_name(prop_name)
            }
            JsxStyleProps::Minimal => is_component_prop || is_css_prop_name(prop_name),
            JsxStyleProps::None => is_component_prop,
        }
    }

    /// The action of the last `jsxMatchTag` rule matching `tag`, imported from `from`.
    #[must_use]
    pub fn tag_rule(&self, tag: &str, from: Option<&str>) -> Option<&JsxTagAction> {
        self.tag_rules
            .iter()
            .rev()
            .find(|rule| {
                rule.tag.as_ref().is_none_or(|pattern| pattern.matches(tag))
                    && rule
                        .from
                        .as_ref()
                        .is_none_or(|pattern| from.is_some_and(|from| pattern.matches(from)))
            })
            .map(|rule| &rule.action)
    }

    #[must_use]
    pub fn tag_rules_use_from(&self) -> bool {
        self.tag_rules.iter().any(|rule| rule.from.is_some())
    }

    /// Drops props whose value can't be a style, such as `columns={[{ header }]}` on a
    /// component Panda doesn't own. Conditions and `css` props are kept as written.
    pub(crate) fn retain_style_values(&self, data: &mut Literal) {
        if let Literal::Object(entries) = data {
            entries.retain(|(key, value)| {
                is_css_prop_name(key) || self.is_condition_key(key) || self.is_style_value(value)
            });
        }
    }

    fn is_style_value(&self, value: &Literal) -> bool {
        match value {
            Literal::Object(entries) => entries
                .iter()
                .all(|(key, value)| self.is_condition_key(key) && self.is_style_value(value)),
            Literal::Array(items) => items
                .iter()
                .all(|item| !matches!(item, Literal::Array(_)) && self.is_style_value(item)),
            Literal::Conditional(branches) => {
                branches.iter().all(|branch| self.is_style_value(branch))
            }
            _ => true,
        }
    }

    fn is_condition_key(&self, key: &str) -> bool {
        key == "base"
            || key.starts_with('_')
            || key.starts_with('@')
            || key.contains('&')
            || self.condition_names.contains(key)
    }

    fn is_strict_component(&self, tag_name: &str) -> bool {
        if self.component_strict.contains(tag_name) {
            return true;
        }
        if let Some(regex_set) = &self.component_regex_strict_set {
            return regex_set.is_match(tag_name);
        }
        self.component_regex_strict
            .iter()
            .any(|regex| regex.is_match(tag_name))
    }

    fn is_blocklisted_prop(&self, tag_name: &str, prop_name: &str) -> bool {
        self.component_blocklist
            .get(tag_name)
            .is_some_and(|props| props.contains(prop_name))
            || self.regex_blocklist_contains(tag_name, prop_name)
    }

    fn regex_props_contain(&self, tag_name: &str, prop_name: &str) -> bool {
        if let Some(regex_set) = &self.component_regex_prop_set {
            return regex_set.matches(tag_name).into_iter().any(|index| {
                self.component_regex_props
                    .get(index)
                    .is_some_and(|(_, props)| props.contains(prop_name))
            });
        }
        self.component_regex_props
            .iter()
            .any(|(regex, props)| regex.is_match(tag_name) && props.contains(prop_name))
    }

    fn regex_blocklist_contains(&self, tag_name: &str, prop_name: &str) -> bool {
        if let Some(regex_set) = &self.component_regex_blocklist_set {
            return regex_set.matches(tag_name).into_iter().any(|index| {
                self.component_regex_blocklist
                    .get(index)
                    .is_some_and(|(_, props)| props.contains(prop_name))
            });
        }
        self.component_regex_blocklist
            .iter()
            .any(|(regex, props)| regex.is_match(tag_name) && props.contains(prop_name))
    }
}

pub(crate) fn is_uppercase_component_tag(tag_name: &str) -> bool {
    tag_name
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_uppercase())
}

fn regex_set_from_regexes(regexes: &[Regex]) -> Option<RegexSet> {
    (!regexes.is_empty())
        .then(|| RegexSet::new(regexes.iter().map(Regex::as_str)).ok())
        .flatten()
}

fn regex_set_from_regex_pairs(regexes: &[(Regex, Arc<FxHashSet<String>>)]) -> Option<RegexSet> {
    (!regexes.is_empty())
        .then(|| RegexSet::new(regexes.iter().map(|(regex, _)| regex.as_str())).ok())
        .flatten()
}

impl Matchers {
    /// Used by the call-site and JSX visitors to validate namespace
    /// property names (`p.css` is OK only if `css` is in the css
    /// matcher's allowlist).
    #[must_use]
    pub fn category_accepts_name(&self, category: MatchCategory, name: &str) -> bool {
        let matcher = match category {
            MatchCategory::Css => &self.css,
            MatchCategory::Recipe => &self.recipe,
            MatchCategory::Pattern => &self.pattern,
            MatchCategory::Tokens => &self.tokens,
            MatchCategory::Jsx => match self.jsx.as_ref() {
                Some(m) => m,
                None => return false,
            },
        };
        matcher.names.accepts(name)
    }

    /// True when `name` (a local alias or canonical import name) is a
    /// configured JSX factory that accepts member-chain tags like `<styled.div>`.
    #[must_use]
    pub(crate) fn is_jsx_factory(&self, name: &str) -> bool {
        self.jsx_factories
            .as_ref()
            .is_some_and(|factories| factories.iter().any(|factory| factory == name))
    }
}

/// Render a flattened member-access path back to dotted form:
/// `member_display("styled", &["div"])` → `"styled.div"`.
pub(crate) fn member_display(root: &str, path: &[&str]) -> String {
    let mut out = String::with_capacity(
        root.len()
            + 1
            + path.iter().map(|part| part.len()).sum::<usize>()
            + path.len().saturating_sub(1),
    );
    out.push_str(root);
    for part in path {
        out.push('.');
        out.push_str(part);
    }
    out
}

/// Per-file context shared between the call and JSX visitors.
pub(crate) struct VisitorContext<'a, 'cb> {
    pub aliases: FxHashMap<&'a str, &'a MatchedImport>,
    pub config: &'a ExtractorConfig,
    /// `None` for staged entrypoints (`extract_calls`, `extract_jsx`)
    /// that skip semantic-build cost; `Some` for the combined `extract()`
    /// hot path.
    pub resolver: Option<&'a Resolver<'a, 'cb>>,
    /// Local binding → import path. Filled only when a `jsxMatchTag` rule uses `from`.
    pub import_sources: FxHashMap<&'a str, &'a str>,
}

impl<'a, 'cb> VisitorContext<'a, 'cb> {
    pub(crate) fn new(matched: &'a [MatchedImport], config: &'a ExtractorConfig) -> Self {
        Self {
            aliases: matched.iter().map(|m| (m.alias.as_str(), m)).collect(),
            config,
            resolver: None,
            import_sources: FxHashMap::default(),
        }
    }

    pub(crate) fn with_imports(mut self, imports: &'a [ImportRecord]) -> Self {
        if self.config.jsx.tag_rules_use_from() {
            self.import_sources = crate::imports::import_sources(imports);
        }
        self
    }

    pub(crate) fn with_resolver(mut self, resolver: &'a Resolver<'a, 'cb>) -> Self {
        self.resolver = Some(resolver);
        self
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatchedImport {
    pub category: MatchCategory,
    pub module: String,
    pub name: String,
    pub alias: String,
    pub kind: ImportSpecifierKind,
}

#[must_use]
pub fn match_imports(scan: &ImportScanResult, matchers: &Matchers) -> Vec<MatchedImport> {
    match_import_records(&scan.imports, matchers)
}

/// Default and side-effect imports never match (TS does the same).
/// Type-only imports (declaration or specifier level) are skipped.
#[must_use]
pub fn match_import_records(records: &[ImportRecord], matchers: &Matchers) -> Vec<MatchedImport> {
    match_import_records_resolved(records, matchers, |_| None)
}

/// Like [`match_import_records`], but when a specifier's raw text misses, `resolve`
/// is consulted to follow tsconfig `paths` aliases. It fires only for imports
/// carrying a Panda-named binding, so ordinary imports never touch the filesystem.
#[must_use]
pub fn match_import_records_resolved(
    records: &[ImportRecord],
    matchers: &Matchers,
    mut resolve: impl FnMut(&str) -> Option<String>,
) -> Vec<MatchedImport> {
    let categories = active_categories(matchers);
    let mut out = Vec::new();
    for record in records {
        if record.type_only {
            continue;
        }
        let source_categories = source_categories_for_record(record, &categories, &mut resolve);
        if source_categories.is_empty() {
            continue;
        }
        for specifier in &record.specifiers {
            if specifier.type_only || specifier.kind == ImportSpecifierKind::Default {
                continue;
            }
            let Some(category) = matching_category_for_specifier(specifier, &source_categories)
            else {
                continue;
            };
            out.push(MatchedImport {
                category,
                module: record.module.clone(),
                name: specifier.imported.clone(),
                alias: specifier.local.clone(),
                kind: specifier.kind,
            });
        }
    }
    out
}

/// Categories whose import modules match `record` — by raw text, falling back to
/// resolving tsconfig `paths` aliases when a Panda-named binding is present.
fn source_categories_for_record<'a>(
    record: &ImportRecord,
    categories: &[(MatchCategory, &'a Matcher)],
    resolve: &mut impl FnMut(&str) -> Option<String>,
) -> SmallVec<[(MatchCategory, &'a Matcher); 5]> {
    let by_text: SmallVec<[(MatchCategory, &Matcher); 5]> = categories
        .iter()
        .copied()
        .filter(|(_, matcher)| matcher.accepts_module(&record.module))
        .collect();
    if !by_text.is_empty() {
        return by_text;
    }
    if has_panda_named_specifier(record, categories)
        && let Some(resolved) = resolve(&record.module)
    {
        return categories
            .iter()
            .copied()
            .filter(|(_, matcher)| matcher.accepts_module(&resolved))
            .collect();
    }
    SmallVec::new()
}

fn matching_category_for_specifier(
    specifier: &ImportSpecifier,
    source_categories: &[(MatchCategory, &Matcher)],
) -> Option<MatchCategory> {
    source_categories.iter().find_map(|(category, matcher)| {
        (specifier.kind == ImportSpecifierKind::Namespace
            || matcher.names.accepts(&specifier.imported))
        .then_some(*category)
    })
}

fn has_panda_named_specifier(
    record: &ImportRecord,
    categories: &[(MatchCategory, &Matcher)],
) -> bool {
    record.specifiers.iter().any(|specifier| {
        !specifier.type_only
            && specifier.kind != ImportSpecifierKind::Default
            && (specifier.kind == ImportSpecifierKind::Namespace
                || categories
                    .iter()
                    .any(|(_, matcher)| matcher.names.accepts(&specifier.imported)))
    })
}

fn active_categories(matchers: &Matchers) -> SmallVec<[(MatchCategory, &Matcher); 5]> {
    let mut categories: SmallVec<[(MatchCategory, &Matcher); 5]> = SmallVec::new();
    categories.extend([
        (MatchCategory::Css, &matchers.css),
        (MatchCategory::Tokens, &matchers.tokens),
        (MatchCategory::Recipe, &matchers.recipe),
        (MatchCategory::Pattern, &matchers.pattern),
    ]);
    if let Some(jsx) = matchers.jsx.as_ref() {
        categories.push((MatchCategory::Jsx, jsx));
    }
    categories
}
