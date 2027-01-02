//! Canonical merge keys shared by finite and partial CSS lowering.

use pandacss_encoder::Encoder;
use pandacss_extractor::{StyleObject, StyleSpread, StyleTree, project_literal};
use pandacss_literal::Literal;
use pandacss_utility::ShorthandPolicy;
use rustc_hash::{FxHashMap, FxHashSet};

use pandacss_system::System;

type StyleKey = (String, Vec<Box<str>>);

#[derive(Debug, Default)]
pub(super) struct StyleKeys {
    atoms: FxHashSet<StyleKey>,
    styles: Vec<Literal>,
}

#[derive(Debug, Default)]
pub(super) struct StylePaths(FxHashMap<Vec<String>, Vec<(usize, Literal)>>);

impl StylePaths {
    pub(super) fn insert(&mut self, owner: usize, style: &Literal) {
        self.collect(owner, style, &mut Vec::new());
    }

    fn collect(&mut self, owner: usize, value: &Literal, path: &mut Vec<String>) {
        if let Literal::Object(entries) = value {
            for (key, value) in entries {
                path.push(key.clone());
                self.collect(owner, value, path);
                path.pop();
            }
            return;
        }
        if let Literal::Conditional(branches) = value {
            for branch in branches {
                self.collect(owner, branch, path);
            }
            return;
        }
        let values = self.0.entry(path.clone()).or_default();
        if !values.iter().any(|(o, v)| *o == owner && v == value) {
            values.push((owner, value.clone()));
        }
    }

    pub(super) fn has_override(&self) -> bool {
        self.0.iter().any(|(path, values)| {
            let replaced = values.iter().enumerate().any(|(index, (owner, value))| {
                values[index + 1..]
                    .iter()
                    .any(|(other, next)| other != owner && next != value)
            });
            replaced
                || (1..path.len()).any(|end| {
                    self.0.get(&path[..end]).is_some_and(|parents| {
                        parents
                            .iter()
                            .any(|(parent, _)| values.iter().any(|(owner, _)| owner != parent))
                    })
                })
        })
    }
}

/// Values do not affect merge conflicts. Encode marker values through the same
/// normalizer as real styles to resolve shorthands and responsive conditions.
#[must_use]
pub(super) fn style_keys(system: &System, tree: &StyleTree) -> Option<StyleKeys> {
    let literal = project_literal(&marker_tree(tree)?)?;
    let mut keys = StyleKeys::default();
    collect_keys(system, &literal, &mut Vec::new(), &mut keys.atoms)?;
    collect_styles(system, literal, &mut keys.styles);
    Some(keys)
}

fn collect_keys(
    system: &System,
    value: &Literal,
    path: &mut Vec<String>,
    keys: &mut FxHashSet<StyleKey>,
) -> Option<()> {
    match value {
        Literal::Object(entries) => {
            for (key, value) in entries {
                path.push(key.clone());
                collect_keys(system, value, path, keys)?;
                path.pop();
            }
        }
        Literal::Conditional(items) => {
            for item in items {
                collect_keys(system, item, path, keys)?;
            }
        }
        Literal::Array(items) if path.is_empty() => {
            for item in items {
                collect_keys(system, item, path, keys)?;
            }
        }
        _ => {
            let mut literal = value.clone();
            for key in path.iter().rev() {
                literal = Literal::Object(vec![(key.clone(), literal)]);
            }
            let mut encoder = Encoder::with_conditions(system.conditions().clone());
            system.encode_style(&mut encoder, &literal, ShorthandPolicy::UserFacing);
            if encoder.has_nested_properties() {
                return None;
            }
            let atoms = encoder.into_atoms();
            // A scalar at a selector/condition scope can overwrite its subtree.
            // Without a canonical leaf key, independence cannot be proved.
            if atoms.is_empty() {
                return None;
            }
            keys.extend(
                atoms
                    .into_iter()
                    .map(|atom| (atom.prop().to_owned(), atom.conditions().to_vec())),
            );
        }
    }
    Some(())
}

fn collect_styles(system: &System, value: Literal, styles: &mut Vec<Literal>) {
    match value {
        Literal::Array(items) | Literal::Conditional(items) => {
            for item in items {
                collect_styles(system, item, styles);
            }
        }
        Literal::Object(_) => styles.push(system.resolved_style_literal(&value)),
        _ => {}
    }
}

#[must_use]
pub(super) fn insert_disjoint(keys: &mut StyleKeys, next: StyleKeys) -> Option<()> {
    if !keys.atoms.is_disjoint(&next.atoms) {
        return None;
    }
    let mut paths = StylePaths::default();
    for (owner, styles) in [&keys.styles, &next.styles].into_iter().enumerate() {
        for style in styles {
            paths.insert(owner, style);
        }
    }
    if paths.has_override() {
        return None;
    }
    keys.atoms.extend(next.atoms);
    keys.styles.extend(next.styles);
    Some(())
}

fn marker_tree(tree: &StyleTree) -> Option<StyleTree> {
    Some(match tree {
        StyleTree::Object(object) => StyleTree::Object(StyleObject {
            entries: object
                .entries
                .iter()
                .map(|(key, value)| Some((key.clone(), marker_tree(value)?)))
                .collect::<Option<_>>()?,
            spreads: object
                .spreads
                .iter()
                .map(marker_spread)
                .collect::<Option<_>>()?,
        }),
        StyleTree::Array(items) => {
            StyleTree::Array(items.iter().map(marker_tree).collect::<Option<_>>()?)
        }
        StyleTree::Ternary {
            test,
            consequent,
            alternate,
        } => StyleTree::Ternary {
            test: *test,
            consequent: Box::new(marker_tree(consequent)?),
            alternate: Box::new(marker_tree(alternate)?),
        },
        StyleTree::And { test, value } => StyleTree::And {
            test: *test,
            value: Box::new(marker_tree(value)?),
        },
        StyleTree::Branches(_) => return None,
        _ => StyleTree::String("__panda_merge_key__".into()),
    })
}

fn marker_spread(spread: &StyleSpread) -> Option<StyleSpread> {
    Some(match spread {
        StyleSpread::Ternary {
            test,
            consequent,
            alternate,
            overridden,
        } => StyleSpread::Ternary {
            test: *test,
            consequent: marker_tree(consequent)?,
            alternate: marker_tree(alternate)?,
            overridden: overridden.clone(),
        },
        StyleSpread::And {
            test,
            value,
            overridden,
        } => StyleSpread::And {
            test: *test,
            value: marker_tree(value)?,
            overridden: overridden.clone(),
        },
        StyleSpread::Open { .. } | StyleSpread::OpenWithFallback { .. } => return None,
    })
}
