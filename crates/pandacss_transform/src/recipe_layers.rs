//! Prints recipe layers as class names. A class only replaces one with the same conditions, so
//! styles a later layer replaces outright are guarded by that layer being inactive.

use pandacss_literal::Literal;
use pandacss_system::System;

use super::js;

pub(crate) struct ClassFragment {
    pub(crate) code: String,
    pub(crate) optional: bool,
}

impl ClassFragment {
    pub(crate) fn static_value(code: String) -> Self {
        Self {
            code,
            optional: false,
        }
    }

    pub(crate) fn optional(code: String) -> Self {
        Self {
            code,
            optional: true,
        }
    }
}

pub(crate) enum LayerSelector {
    Base,
    Variant { selection: usize },
    Compound { condition: String },
}

struct LayerOption<'a> {
    key: &'a str,
    style: &'a Literal,
    normalized: Literal,
}

/// Styles applied together: the base, one variant group or one compound.
pub(crate) struct RecipeLayer<'a> {
    selector: LayerSelector,
    options: Vec<LayerOption<'a>>,
    class_name: Option<&'a str>,
}

impl<'a> RecipeLayer<'a> {
    pub(crate) fn new(
        system: &System,
        selector: LayerSelector,
        options: impl IntoIterator<Item = (&'a str, &'a Literal)>,
    ) -> Self {
        let options = options
            .into_iter()
            .map(|(key, style)| LayerOption {
                key,
                style,
                normalized: system.normalized_style_literal(style),
            })
            .collect();
        Self {
            selector,
            options,
            class_name: None,
        }
    }

    /// A base or compound, which has a single style.
    pub(crate) fn single(
        system: &System,
        selector: LayerSelector,
        style: Option<&'a Literal>,
    ) -> Self {
        Self::new(system, selector, style.map(|style| ("", style)))
    }

    /// A compound's authored class name is printed in place of its styles.
    pub(crate) fn compound(
        system: &System,
        condition: String,
        class_name: Option<&'a str>,
        style: Option<&'a Literal>,
    ) -> Self {
        let style = style.filter(|_| class_name.is_none());
        Self {
            class_name: class_name.filter(|name| !name.is_empty()),
            ..Self::single(system, LayerSelector::Compound { condition }, style)
        }
    }

    pub(crate) fn is_replaced_by(&self, later: &[RecipeLayer<'_>]) -> bool {
        self.options
            .iter()
            .any(|option| !replacing_options(option, later).is_empty())
    }

    /// `None` when a style can't be encoded.
    pub(crate) fn print(
        &self,
        system: &System,
        later: &[RecipeLayer<'_>],
    ) -> Option<Vec<ClassFragment>> {
        if let Some(class_name) = self.class_name {
            let entries = [("", class_name.to_owned())];
            return Some(vec![self.selector.fragment("", &entries)]);
        }
        let mut groups: Vec<(String, Vec<(&str, String)>)> = Vec::new();
        for option in &self.options {
            for (guard, classes) in option.guarded_classes(system, later)? {
                if classes.is_empty() {
                    continue;
                }
                match groups.iter_mut().find(|(existing, _)| *existing == guard) {
                    Some((_, entries)) => entries.push((option.key, classes)),
                    None => groups.push((guard, vec![(option.key, classes)])),
                }
            }
        }
        Some(
            groups
                .into_iter()
                .map(|(guard, entries)| self.selector.fragment(&guard, &entries))
                .collect(),
        )
    }
}

impl LayerOption<'_> {
    /// Class names grouped by the guard they need; empty when they always apply.
    fn guarded_classes(
        &self,
        system: &System,
        later: &[RecipeLayer<'_>],
    ) -> Option<Vec<(String, String)>> {
        let replacing = replacing_options(self, later);
        if replacing.is_empty() {
            return Some(vec![(String::new(), style_classes(system, self.style)?)]);
        }
        let mut groups = Vec::new();
        let styles = replacing
            .iter()
            .enumerate()
            .map(|(id, (_, option))| (id, &option.normalized))
            .collect::<Vec<_>>();
        group_by_replacement(&self.normalized, &styles, &[], &mut Vec::new(), &mut groups);
        groups
            .into_iter()
            .map(|(replaced_by, style)| {
                let replaced_by = replaced_by.iter().map(|id| replacing[*id]);
                Some((
                    print_guard(&replaced_by.collect::<Vec<_>>(), later),
                    style_classes(system, &style)?,
                ))
            })
            .collect()
    }
}

impl LayerSelector {
    fn fragment(&self, guard: &str, entries: &[(&str, String)]) -> ClassFragment {
        let classes = js::string(&entries[0].1);
        let code = match self {
            Self::Base if guard.is_empty() => return ClassFragment::static_value(classes),
            Self::Base => classes,
            Self::Variant { selection } => {
                let fields = entries
                    .iter()
                    .map(|(key, classes)| js::field(key, js::string(classes)));
                format!("{}[v{selection}]", js::object(fields))
            }
            Self::Compound { condition } => format!("{condition} && {classes}"),
        };
        ClassFragment::optional(if guard.is_empty() {
            code
        } else {
            format!("{guard} && {code}")
        })
    }
}

/// An empty style object has no classes, where `class_names_for_style_literal`
/// reports it as unprintable and would keep the whole recipe on the runtime.
fn style_classes(system: &System, style: &Literal) -> Option<String> {
    if matches!(style, Literal::Object(entries) if entries.is_empty()) {
        return Some(String::new());
    }
    Some(system.class_names_for_style_literal(style)?.join(" "))
}

/// Later options, with their layer index, that replace part of `option`.
fn replacing_options<'a>(
    option: &LayerOption<'_>,
    later: &'a [RecipeLayer<'_>],
) -> Vec<(usize, &'a LayerOption<'a>)> {
    later
        .iter()
        .enumerate()
        .flat_map(|(index, layer)| layer.options.iter().map(move |option| (index, option)))
        .filter(|(_, later)| replaces_any(&option.normalized, &later.normalized))
        .collect()
}

fn print_guard(replaced_by: &[(usize, &LayerOption<'_>)], later: &[RecipeLayer<'_>]) -> String {
    let guards = later.iter().enumerate().filter_map(|(index, layer)| {
        let mut keys = replaced_by
            .iter()
            .filter(|(layer, _)| *layer == index)
            .map(|(_, option)| option.key)
            .peekable();
        keys.peek()?;
        Some(match &layer.selector {
            LayerSelector::Base => "false".to_owned(),
            LayerSelector::Variant { selection } => {
                let options = js::object(keys.map(|key| js::field(key, 1)));
                format!("!{options}[v{selection}]")
            }
            LayerSelector::Compound { condition } => format!("!({condition})"),
        })
    });
    guards.collect::<Vec<_>>().join(" && ")
}

/// Split `style` into one object per set of `later` styles that replace it.
fn group_by_replacement<'a>(
    style: &'a Literal,
    later: &[(usize, &Literal)],
    replaced_by: &[usize],
    path: &mut Vec<&'a str>,
    groups: &mut Vec<(Vec<usize>, Literal)>,
) {
    let Literal::Object(entries) = style else {
        let group = groups
            .iter()
            .position(|(ids, _)| ids == replaced_by)
            .unwrap_or_else(|| {
                groups.push((replaced_by.to_vec(), Literal::Object(Vec::new())));
                groups.len() - 1
            });
        insert_at(&mut groups[group].1, path, style);
        return;
    };
    for (key, value) in entries {
        let mut replaced_by = replaced_by.to_vec();
        let mut nested = Vec::new();
        for (id, later) in later {
            let Some(later) = object_entry(later, key) else {
                continue;
            };
            if replaces(value, later) {
                replaced_by.push(*id);
            } else {
                nested.push((*id, later));
            }
        }
        path.push(key);
        group_by_replacement(value, &nested, &replaced_by, path, groups);
        path.pop();
    }
}

fn insert_at(style: &mut Literal, path: &[&str], value: &Literal) {
    let Some((key, rest)) = path.split_first() else {
        *style = value.clone();
        return;
    };
    let Literal::Object(entries) = style else {
        return;
    };
    let index = entries
        .iter()
        .position(|(name, _)| name == key)
        .unwrap_or_else(|| {
            entries.push(((*key).to_owned(), Literal::Object(Vec::new())));
            entries.len() - 1
        });
    insert_at(&mut entries[index].1, rest, value);
}

fn replaces_any(earlier: &Literal, later: &Literal) -> bool {
    match earlier {
        Literal::Object(entries) => entries.iter().any(|(key, earlier)| {
            object_entry(later, key)
                .is_some_and(|later| replaces(earlier, later) || replaces_any(earlier, later))
        }),
        Literal::Conditional(branches) => branches
            .iter()
            .any(|branch| replaces(branch, later) || replaces_any(branch, later)),
        _ => false,
    }
}

/// Whether merging drops `earlier` in a way the classes of `later` can't.
fn replaces(earlier: &Literal, later: &Literal) -> bool {
    match (earlier, later) {
        (Literal::Object(_), Literal::Object(_)) => false,
        (Literal::Object(_), _) => true,
        (_, Literal::Object(later)) => !later.iter().any(is_base_value),
        _ => false,
    }
}

fn is_base_value((key, value): &(String, Literal)) -> bool {
    key == "base" && !matches!(value, Literal::Object(_))
}

fn object_entry<'a>(style: &'a Literal, key: &str) -> Option<&'a Literal> {
    let Literal::Object(entries) = style else {
        return None;
    };
    entries
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}
