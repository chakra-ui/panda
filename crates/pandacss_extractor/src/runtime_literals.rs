use pandacss_literal::Literal;
use pandacss_shared::Span;

use crate::style_tree::{StyleObject, StyleSpread, StyleTree};

const MAX_RUNTIME_LITERALS: usize = 64;
#[must_use]
pub(crate) fn runtime_literals(tree: &StyleTree, source: Option<&str>) -> Vec<Literal> {
    let mut choices = Choices {
        source,
        ..Choices::default()
    };
    let mut known = Vec::new();
    for _ in 0..MAX_RUNTIME_LITERALS {
        if let Some(value) = resolve(tree, &mut choices)
            && !choices.met_unknown
            && !known.contains(&value)
        {
            known.push(value);
        }
        if !choices.advance() {
            break;
        }
    }
    known
}
#[derive(Default)]
struct Choices<'s> {
    source: Option<&'s str>,
    path: Vec<(usize, usize)>,
    depth: usize,
    decided: Vec<(&'s str, bool)>,
    nullish: Vec<(&'s str, bool)>,
    met_unknown: bool,
}

impl<'s> Choices<'s> {
    fn pick(&mut self, count: usize) -> usize {
        if self.depth == self.path.len() {
            self.path.push((0, count));
        }
        let (picked, _) = self.path[self.depth];
        self.depth += 1;
        picked
    }

    fn holds(&mut self, test: Span) -> bool {
        let Some((name, negated)) = self.repeatable_test(test) else {
            return self.pick(2) == 0;
        };
        if let Some((_, value)) = self.decided.iter().find(|(decided, _)| *decided == name) {
            return *value != negated;
        }
        let holds = self.pick(2) == 0;
        self.decided.push((name, holds != negated));
        holds
    }
    fn falsy_value(&mut self, test: Span) -> Literal {
        let written = self.written(test);
        if written.is_some_and(is_boolean_test) {
            return Literal::Bool(false);
        }
        let name = self.repeatable_test(test).map(|(name, _)| name);
        let decided = self
            .nullish
            .iter()
            .find(|(decided, _)| Some(*decided) == name)
            .map(|(_, nullish)| *nullish);
        let nullish = decided.unwrap_or_else(|| self.pick(2) == 1);
        if let Some(name) = name
            && decided.is_none()
        {
            self.nullish.push((name, nullish));
        }
        if nullish {
            Literal::Null
        } else {
            Literal::Bool(false)
        }
    }

    fn written(&self, test: Span) -> Option<&'s str> {
        self.source?
            .get(test.start as usize..test.end as usize)
            .map(str::trim)
    }

    fn repeatable_test(&self, test: Span) -> Option<(&'s str, bool)> {
        let written = self.written(test)?;
        if let Some(name) = written.strip_prefix('!')
            && is_member_path(name)
        {
            return Some((name, true));
        }
        let repeatable = !written.contains(['(', '`', '+', '-', '[']) && !has_assignment(written);
        repeatable.then_some((written, false))
    }

    fn advance(&mut self) -> bool {
        self.depth = 0;
        self.decided.clear();
        self.nullish.clear();
        self.met_unknown = false;
        while let Some((picked, count)) = self.path.pop() {
            if picked + 1 < count {
                self.path.push((picked + 1, count));
                return true;
            }
        }
        false
    }
}

fn is_member_path(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
}

fn is_boolean_test(text: &str) -> bool {
    let compares = ["==", "!=", "<", ">"]
        .iter()
        .any(|operator| text.contains(operator));
    (text.starts_with('!') || compares)
        && !["&&", "||", "?", "("]
            .iter()
            .any(|part| text.contains(part))
}

fn has_assignment(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.iter().enumerate().any(|(index, byte)| {
        *byte == b'='
            && bytes.get(index + 1) != Some(&b'=')
            && !matches!(
                index.checked_sub(1).map(|previous| bytes[previous]),
                Some(b'=' | b'!' | b'<' | b'>')
            )
    })
}

fn resolve(tree: &StyleTree, choices: &mut Choices<'_>) -> Option<Literal> {
    match tree {
        StyleTree::String(value) => Some(Literal::String(value.clone())),
        StyleTree::Number(value) => Some(Literal::Number(*value)),
        StyleTree::Bool(value) => Some(Literal::Bool(*value)),
        StyleTree::Null => Some(Literal::Null),
        StyleTree::Token { path, value } => Some(Literal::Token {
            path: path.clone(),
            value: value.clone(),
        }),
        StyleTree::Open { .. } => {
            choices.met_unknown = true;
            None
        }
        StyleTree::OpenWithFallback { fallback, .. } => resolve(fallback, choices),
        StyleTree::And { test, value } => {
            if choices.holds(*test) {
                resolve(value, choices)
            } else {
                Some(choices.falsy_value(*test))
            }
        }
        StyleTree::Ternary {
            test,
            consequent,
            alternate,
        } => {
            let arm = if choices.holds(*test) {
                consequent
            } else {
                alternate
            };
            resolve(arm, choices)
        }
        StyleTree::Branches(items) => {
            if items.is_empty() {
                return None;
            }
            let picked = choices.pick(items.len());
            resolve(&items[picked], choices)
        }
        StyleTree::Array(items) => Some(Literal::Array(
            items
                .iter()
                .map(|item| resolve(item, choices).unwrap_or(Literal::Null))
                .collect(),
        )),
        StyleTree::Object(object) => Some(Literal::Object(resolve_object(object, choices))),
    }
}

fn resolve_object(object: &StyleObject, choices: &mut Choices<'_>) -> Vec<(String, Literal)> {
    let mut entries = Vec::with_capacity(object.entries.len());
    for (key, value) in &object.entries {
        if let Some(value) = resolve(value, choices) {
            Literal::upsert_object_entry(&mut entries, key.clone(), value);
        }
    }
    for spread in &object.spreads {
        let (value, overridden) = match spread {
            StyleSpread::Ternary {
                test,
                consequent,
                alternate,
                overridden,
            } => {
                let arm = if choices.holds(*test) {
                    consequent
                } else {
                    alternate
                };
                (arm, overridden)
            }
            StyleSpread::And {
                test,
                value,
                overridden,
            } => {
                if !choices.holds(*test) {
                    continue;
                }
                (value, overridden)
            }
            StyleSpread::OpenWithFallback {
                fallback,
                overridden,
            } => (fallback, overridden),
            StyleSpread::Open { .. } => {
                choices.met_unknown = true;
                continue;
            }
        };
        let Some(Literal::Object(properties)) = resolve(value, choices) else {
            continue;
        };
        for (key, value) in properties {
            if !overridden.contains(&key) {
                Literal::upsert_object_entry(&mut entries, key, value);
            }
        }
    }
    entries
}
