//! See `design-notes/selector-matching.md`.

use crate::selector::split_selector_list;
use crate::selector_parts::{PartKind, selector_parts};
use crate::selector_rank::{Specificity, selector_rank};

const MAX_BRANCHES: usize = 64;

pub(crate) struct Branch {
    /// `None` when a functional pseudo-element (`::part(a)`) leaves it open.
    styled_box: Option<String>,
    specificity: Specificity,
    picks: Vec<Pick>,
}

#[derive(Clone)]
struct Pick {
    condition: usize,
    selector: String,
    from_list: bool,
}

pub(crate) fn branches<'a>(
    selectors: impl IntoIterator<Item = (&'a str, usize)>,
) -> Option<Vec<Branch>> {
    let mut branches = vec![Branch::root()];

    for (selector, condition) in selectors {
        let items = list_items(selector, condition);

        if branches.len() * items.len() > MAX_BRANCHES {
            return None;
        }

        branches = branches
            .iter()
            .flat_map(|branch| items.iter().map(move |item| branch.join(item)))
            .collect();
    }

    Some(branches)
}

pub(crate) fn find_tie<'a>(a: &'a [Branch], b: &'a [Branch]) -> Option<(&'a Branch, &'a Branch)> {
    a.iter()
        .find_map(|a| b.iter().find(|b| a.ties_with(b)).map(|b| (a, b)))
}

impl Branch {
    fn root() -> Self {
        Self {
            styled_box: Some(String::new()),
            specificity: Specificity::default(),
            picks: Vec::new(),
        }
    }

    fn join(&self, item: &Branch) -> Self {
        let styled_box = self
            .styled_box
            .as_ref()
            .zip(item.styled_box.as_ref())
            .map(|(stack, item)| format!("{stack}{item}"));

        Self {
            styled_box,
            specificity: self.specificity + item.specificity,
            picks: self.picks.iter().chain(&item.picks).cloned().collect(),
        }
    }

    fn ties_with(&self, other: &Branch) -> bool {
        let same_box = match (&self.styled_box, &other.styled_box) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        };

        same_box && self.specificity == other.specificity
    }

    pub(crate) fn labels(&self, conditions: &[&str]) -> Vec<String> {
        conditions
            .iter()
            .enumerate()
            .map(|(index, condition)| match self.picks_of(index).as_slice() {
                [pick] => pick.label(condition),
                _ => (*condition).to_owned(),
            })
            .collect()
    }

    pub(crate) fn nested_labels(&self, conditions: &[&str]) -> Option<Vec<String>> {
        let mut labels = Vec::new();

        for (index, condition) in conditions.iter().enumerate() {
            let picks = self.picks_of(index);

            if let [pick] = picks.as_slice() {
                if !pick.has_pseudo_element() {
                    labels.push(pick.label(condition));
                    continue;
                }

                match without_pseudo_elements(&pick.selector)? {
                    "" | "&" => {}
                    rest => labels.push(rest.to_owned()),
                }
            } else if picks.iter().any(|pick| pick.has_pseudo_element()) {
                return None;
            } else {
                labels.push((*condition).to_owned());
            }
        }

        (!labels.is_empty()).then_some(labels)
    }

    fn picks_of(&self, condition: usize) -> Vec<&Pick> {
        self.picks
            .iter()
            .filter(|pick| pick.condition == condition)
            .collect()
    }
}

impl Pick {
    fn label(&self, condition: &str) -> String {
        if self.from_list {
            self.selector.clone()
        } else {
            condition.to_owned()
        }
    }

    fn has_pseudo_element(&self) -> bool {
        selector_parts(&self.selector).any(|part| is_pseudo_element(&part.kind))
    }
}

fn list_items(selector: &str, condition: usize) -> Vec<Branch> {
    let items = split_selector_list(selector);
    let from_list = items.len() > 1;

    items
        .into_iter()
        .map(|item| Branch {
            styled_box: styled_box(item),
            specificity: selector_rank(item).specificity,
            picks: vec![Pick {
                condition,
                selector: item.to_owned(),
                from_list,
            }],
        })
        .collect()
}

fn styled_box(selector: &str) -> Option<String> {
    let mut chain = String::new();

    for part in selector_parts(selector) {
        if let PartKind::Pseudo {
            element: true,
            name,
            args,
        } = part.kind
        {
            if args.is_some() {
                return None;
            }

            chain.push_str("::");
            chain.push_str(&canonical_pseudo_element(name));
        }
    }

    Some(chain)
}

/// `None` when dropping them changes what it matches, as with `::part(b)` or `::before:hover`.
fn without_pseudo_elements(selector: &str) -> Option<&str> {
    let mut parts = selector_parts(selector).skip_while(|part| !is_pseudo_element(&part.kind));
    let first = parts.next()?;

    (is_plain_pseudo_element(&first.kind) && parts.all(|part| is_plain_pseudo_element(&part.kind)))
        .then(|| selector[..first.span.start].trim())
}

fn is_plain_pseudo_element(kind: &PartKind<'_>) -> bool {
    matches!(
        kind,
        PartKind::Pseudo {
            element: true,
            args: None,
            ..
        }
    )
}

fn is_pseudo_element(kind: &PartKind<'_>) -> bool {
    matches!(kind, PartKind::Pseudo { element: true, .. })
}

/// Vendor aliases style the same box as the standard pseudo-element.
fn canonical_pseudo_element(name: &str) -> String {
    let name = name.to_ascii_lowercase();

    let standard = match name.as_str() {
        "-webkit-input-placeholder" | "-moz-placeholder" | "-ms-input-placeholder" => "placeholder",
        "-moz-selection" => "selection",
        "-webkit-file-upload-button" | "-ms-browse" => "file-selector-button",
        "-webkit-backdrop" | "-ms-backdrop" => "backdrop",
        _ => return name,
    };

    standard.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(selector: &str) -> Vec<Option<String>> {
        list_items(selector, 0)
            .into_iter()
            .map(|item| item.styled_box)
            .collect()
    }

    fn scores_like(selector: &str, plain: &str) {
        assert_eq!(
            selector_rank(selector).specificity,
            selector_rank(plain).specificity,
            "{selector} should score like {plain}"
        );
    }

    #[test]
    fn reads_the_box_a_selector_styles() {
        assert_eq!(boxes("&[data-x]"), [Some(String::new())]);
        assert_eq!(boxes("&::before"), [Some("::before".into())]);
        assert_eq!(boxes("&::before:hover"), [Some("::before".into())]);
        assert_eq!(
            boxes("&::before::marker"),
            [Some("::before::marker".into())]
        );
    }

    #[test]
    fn folds_spellings_of_one_pseudo_element() {
        assert_eq!(boxes("&:before"), [Some("::before".into())]);
        assert_eq!(boxes("&::BEFORE"), [Some("::before".into())]);
        assert_eq!(
            boxes("&::-webkit-input-placeholder"),
            [Some("::placeholder".into())]
        );
        assert_eq!(boxes("&::-moz-selection"), [Some("::selection".into())]);
        assert_eq!(
            boxes("&::-webkit-file-upload-button"),
            [Some("::file-selector-button".into())]
        );
    }

    #[test]
    fn keeps_distinct_pseudo_elements_apart() {
        assert_eq!(
            boxes("&::-webkit-details-marker"),
            [Some("::-webkit-details-marker".into())]
        );
        assert_eq!(
            boxes("&::-webkit-scrollbar-thumb"),
            [Some("::-webkit-scrollbar-thumb".into())]
        );
    }

    #[test]
    fn leaves_functional_pseudo_elements_open() {
        assert_eq!(boxes("&::part(label)"), [None]);
        assert_eq!(boxes("&::slotted(span)"), [None]);
        assert_eq!(boxes("&::part(label)::before"), [None]);
    }

    #[test]
    fn ignores_what_sits_inside_functional_pseudo_classes() {
        assert_eq!(
            boxes("&:is(:hover, [data-x])::before"),
            [Some("::before".into())]
        );
        assert_eq!(boxes("&:not(.a, .b)"), [Some(String::new())]);
        assert_eq!(
            boxes("&:has(> img, > svg)::after"),
            [Some("::after".into())]
        );
        assert_eq!(boxes("&:where(.a, .b)"), [Some(String::new())]);
    }

    #[test]
    fn ignores_escaped_and_quoted_colons_and_commas() {
        assert_eq!(boxes(".hover\\:before &"), [Some(String::new())]);
        assert_eq!(boxes("&[data-x=\"a::before, b\"]"), [Some(String::new())]);
        assert_eq!(boxes("&[data-x='a,b']::after"), [Some("::after".into())]);
    }

    #[test]
    fn splits_a_selector_list_into_items() {
        assert_eq!(
            boxes("&::marker, &::-webkit-details-marker"),
            [
                Some("::marker".into()),
                Some("::-webkit-details-marker".into())
            ]
        );
        assert_eq!(
            boxes("&::placeholder, &[data-placeholder]"),
            [Some("::placeholder".into()), Some(String::new())]
        );
    }

    #[test]
    fn scores_each_item_on_its_own() {
        let items = list_items("&[data-z]::before, &#x::after", 0);
        let scores: Vec<_> = items.iter().map(|item| item.specificity).collect();

        assert_eq!(scores[0], selector_rank("&[data-z]::before").specificity);
        assert_eq!(scores[1], selector_rank("&#x::after").specificity);
    }

    #[test]
    fn scores_selectors_like_the_cascade() {
        scores_like("&::before", "& div");
        scores_like("&:before", "& div");
        scores_like("&:where(.a, #b)::before", "& div");
        scores_like("&:is(.a, #b)", "&#b");
        scores_like("&:not(.a, #b)", "&#b");
        scores_like("&:has(> .a)", "&.a");
        scores_like("&:nth-child(2n of .a)", "&.a.b");
        scores_like("&::slotted(.a)", "&.a div");
        scores_like("&[data-z]::before", "&.a div");
        scores_like("&#x::after", "&#x div");
        scores_like("&::-webkit-scrollbar-thumb:vertical", "&.a div");
    }

    #[test]
    fn drops_only_trailing_pseudo_elements() {
        assert_eq!(
            without_pseudo_elements("&[data-a]::before"),
            Some("&[data-a]")
        );
        assert_eq!(without_pseudo_elements("&::before::marker"), Some("&"));
        assert_eq!(without_pseudo_elements("&[data-a]"), None);
        assert_eq!(without_pseudo_elements("&::before:hover"), None);
        assert_eq!(
            without_pseudo_elements("&::-webkit-scrollbar-thumb:vertical"),
            None
        );
        assert_eq!(without_pseudo_elements("&[data-a]::part(b)"), None);
        assert_eq!(without_pseudo_elements("&::part(b)::before"), None);
    }

    #[test]
    fn ties_only_on_one_box() {
        let a = branches([("&[data-z]::before, &#x::after", 0)]).unwrap();
        let b = branches([("&[data-a][data-b]::before, &#y::marker", 0)]).unwrap();
        assert!(find_tie(&a, &b).is_none());

        let b = branches([("&[data-a]::before", 0)]).unwrap();
        let (a_branch, _) = find_tie(&a, &b).unwrap();
        assert_eq!(
            a_branch.labels(&["&[data-z]::before, &#x::after"]),
            ["&[data-z]::before"]
        );
    }

    #[test]
    fn treats_an_open_box_as_any_box() {
        let a = branches([("&[data-z]::part(a)", 0)]).unwrap();
        let b = branches([("&[data-a]::part(b)", 0)]).unwrap();
        assert!(find_tie(&a, &b).is_some());
    }

    #[test]
    fn crosses_list_items_across_conditions() {
        let stack = branches([
            ("&:is(:hover, [data-hover])", 0),
            ("&::marker, &::-webkit-details-marker", 1),
        ])
        .unwrap();
        assert_eq!(stack.len(), 2);

        let wide = branches((0..7).map(|index| ("&.a, &.b", index)));
        assert!(wide.is_none());
    }
}
