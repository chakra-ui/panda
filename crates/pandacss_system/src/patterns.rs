use std::borrow::Cow;
use std::sync::Arc;

use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};

use pandacss_literal::Literal;
use pandacss_shared::Diagnostic;

use crate::PatternTransformFn;
use crate::config::PatternDefinition;

/// Maps a pattern's config name and every JSX tag/regex it matches to its entry.
#[derive(Debug, Clone, Default)]
#[doc(hidden)]
pub(crate) struct PatternRegistry {
    exact: FxHashMap<String, PatternEntry>,
    regexes: Vec<(Regex, PatternEntry)>,
}

#[derive(Debug, Clone)]
struct PatternEntry {
    base_name: String,
    property_styles: Arc<FxHashMap<String, bool>>,
    default_values: Option<Arc<Literal>>,
    requires_transform: bool,
    jsx_element: Option<Arc<str>>,
}

/// A pattern call's name and styles after `defaultValues` are applied, ready
/// for the host `transform` callback.
#[doc(hidden)]
pub(crate) struct PatternTransformInput<'a> {
    pub(crate) name: &'a str,
    pub(crate) styles: Cow<'a, Literal>,
}

/// The style object a pattern produces for some props.
pub struct PatternStyles {
    pub styles: Literal,
    /// `false` when the pattern has no transform and `styles` are the props
    /// with defaults applied.
    pub transformed: bool,
}

impl PatternRegistry {
    /// What the runtime's `pattern.raw(props)` returns: defaults applied, then
    /// the pattern's transform, or the props as-is when it has none. `Ok(None)`
    /// when the pattern needs a transform the host didn't supply.
    #[allow(
        clippy::result_large_err,
        reason = "propagates the host callback's Diagnostic unchanged"
    )]
    pub(crate) fn styles(
        &self,
        name: &str,
        props: &Literal,
        transform: Option<&mut PatternTransformFn<'_>>,
    ) -> Result<Option<PatternStyles>, Diagnostic> {
        let input = self.transform_input(name, props);
        let transformed = match transform {
            Some(transform) => transform(input.name, input.styles.as_ref())?,
            None => None,
        };

        Ok(match transformed {
            Some(styles) => Some(PatternStyles {
                styles,
                transformed: true,
            }),
            None if self.requires_transform(name) => None,
            None => Some(PatternStyles {
                styles: input.styles.into_owned(),
                transformed: false,
            }),
        })
    }

    pub(crate) fn from_definitions(definitions: &[PatternDefinition]) -> Self {
        let mut registry = Self::default();
        for definition in definitions {
            let default_values = definition.default_values.clone().map(Arc::new);
            let entry = PatternEntry {
                base_name: definition.name.clone(),
                property_styles: Arc::new(definition.property_styles.clone()),
                default_values,
                requires_transform: definition.requires_transform,
                jsx_element: definition.jsx_element.as_deref().map(Arc::from),
            };

            registry
                .exact
                .insert(definition.name.clone(), entry.clone());
            for jsx_name in &definition.jsx_names {
                registry.exact.insert(jsx_name.clone(), entry.clone());
            }
            registry.regexes.extend(
                definition
                    .jsx_regexes
                    .iter()
                    .cloned()
                    .map(|regex| (regex, entry.clone())),
            );
        }
        registry
    }

    pub(crate) fn property_styles(&self, name: &str) -> Option<&FxHashMap<String, bool>> {
        self.find(name).map(|entry| entry.property_styles.as_ref())
    }

    #[doc(hidden)]
    pub(crate) fn transform_input<'a>(
        &'a self,
        name: &'a str,
        styles: &'a Literal,
    ) -> PatternTransformInput<'a> {
        let Some(entry) = self.find(name) else {
            return PatternTransformInput {
                name,
                styles: Cow::Borrowed(styles),
            };
        };

        PatternTransformInput {
            name: &entry.base_name,
            styles: entry
                .default_values
                .as_ref()
                .map_or(Cow::Borrowed(styles), |defaults| {
                    Cow::Owned(apply_default_values(defaults.as_ref(), styles))
                }),
        }
    }

    /// Keys the pattern fills in when a usage leaves them out.
    pub(crate) fn default_value_keys(&self, name: &str) -> FxHashSet<&str> {
        let Some(Literal::Object(entries)) = self
            .find(name)
            .and_then(|entry| entry.default_values.as_deref())
        else {
            return FxHashSet::default();
        };
        entries.iter().map(|(key, _)| key.as_str()).collect()
    }

    /// Resolve a pattern name or JSX tag to the canonical pattern name.
    #[doc(hidden)]
    pub(crate) fn resolve_name(&self, name: &str) -> Option<&str> {
        self.find(name).map(|entry| entry.base_name.as_str())
    }

    /// The element a pattern's JSX component renders (`jsxElement`), when set.
    pub(crate) fn jsx_element(&self, name: &str) -> Option<&str> {
        self.find(name)
            .and_then(|entry| entry.jsx_element.as_deref())
    }

    #[must_use]
    pub(crate) fn requires_transform(&self, name: &str) -> bool {
        self.find(name)
            .is_some_and(|entry| entry.requires_transform)
    }

    fn find(&self, name: &str) -> Option<&PatternEntry> {
        self.exact.get(name).or_else(|| {
            self.regexes
                .iter()
                .find_map(|(regex, entry)| regex.is_match(name).then_some(entry))
        })
    }
}

fn apply_default_values(defaults: &Literal, styles: &Literal) -> Literal {
    let Literal::Object(default_entries) = defaults else {
        return styles.clone();
    };
    let Literal::Object(style_entries) = styles else {
        return styles.clone();
    };

    let mut out = default_entries.clone();
    for (key, value) in style_entries {
        Literal::upsert_object_entry(&mut out, key.clone(), value.clone());
    }
    Literal::Object(out)
}
