//! Style IR built during extract (span-backed conditionals).
//!
//! Extract builds one [`StyleTree`] per style object; [`project_literal`] feeds
//! encode/NAPI `Literal` `data`. Transform lowers the same tree. See
//! `design-notes/style-tree.md`.

use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ChainElement, ChainExpression,
    ComputedMemberExpression, Expression, LogicalOperator, ObjectExpression, ObjectProperty,
    ObjectPropertyKind, PropertyKind, StaticMemberExpression,
};
use oxc_span::GetSpan;

use pandacss_shared::Span;

use crate::literal::{expression_to_literal, logical_uses_right, property_key_to_string};
use crate::pure_fn::fold_accessor_expr;
use crate::{Literal, Resolver, span_from_oxc};

#[derive(Debug, Clone, PartialEq)]
pub enum StyleTree {
    String(String),
    Number(f64),
    Bool(bool),
    Null,
    Token {
        path: String,
        value: String,
    },
    Object(StyleObject),
    Array(Vec<StyleTree>),
    Ternary {
        test: Span,
        consequent: Box<StyleTree>,
        alternate: Box<StyleTree>,
    },
    And {
        test: Span,
        value: Box<StyleTree>,
    },
    /// Span-less alternatives (`Literal::Conditional`, cross-file imports).
    /// Encode expands all branches; transform cannot rewrite (no local test).
    Branches(Vec<StyleTree>),
    /// Transform cannot rewrite this value, and encode has no fallback.
    Open {
        span: Span,
    },
    /// A runtime-unknown value with a known fallback. Transform bails; encode
    /// uses the fallback.
    OpenWithFallback {
        span: Span,
        fallback: Box<StyleTree>,
    },
}

impl StyleTree {
    /// True for rewrite-critical open leaves (`Open` / `OpenWithFallback`).
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self, Self::Open { .. } | Self::OpenWithFallback { .. })
    }

    #[must_use]
    pub const fn open_span(&self) -> Option<Span> {
        match self {
            Self::Open { span } | Self::OpenWithFallback { span, .. } => Some(*span),
            _ => None,
        }
    }

    pub(crate) fn open_at(expr: &Expression<'_>) -> Self {
        Self::Open {
            span: span_from_oxc(expr.span()),
        }
    }

    fn anchor_open(self, anchor: Span) -> Self {
        match self {
            Self::Open { .. } => Self::Open { span: anchor },
            Self::OpenWithFallback { fallback, .. } => Self::OpenWithFallback {
                span: anchor,
                fallback,
            },
            other => other,
        }
    }

    fn may_be_absent(&self) -> bool {
        match self {
            Self::And { .. } | Self::OpenWithFallback { .. } => true,
            Self::Ternary {
                consequent,
                alternate,
                ..
            } => consequent.is_open() || alternate.is_open(),
            _ => false,
        }
    }

    /// `null`, `undefined`, `false` or `{}`.
    pub(crate) fn sets_nothing(&self) -> bool {
        match self {
            Self::Null | Self::Bool(false) => true,
            Self::Object(object) => object.entries.is_empty() && object.spreads.is_empty(),
            _ => false,
        }
    }

    /// No runtime branch or unknown value anywhere in the tree.
    #[must_use]
    pub(crate) fn is_static(&self) -> bool {
        match self {
            Self::String(_) | Self::Number(_) | Self::Bool(_) | Self::Null | Self::Token { .. } => {
                true
            }
            Self::Object(object) => {
                object.spreads.is_empty()
                    && object.entries.iter().all(|(_, value)| value.is_static())
            }
            Self::Array(items) => items.iter().all(Self::is_static),
            Self::Ternary { .. }
            | Self::And { .. }
            | Self::Branches(_)
            | Self::Open { .. }
            | Self::OpenWithFallback { .. } => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StyleObject {
    pub entries: Vec<(String, StyleTree)>,
    pub spreads: Vec<StyleSpread>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StyleSpread {
    Ternary {
        test: Span,
        consequent: StyleTree,
        alternate: StyleTree,
        /// Keys overwritten by a later static entry.
        overridden: Vec<String>,
    },
    And {
        test: Span,
        value: StyleTree,
        /// Keys overwritten by a later static entry.
        overridden: Vec<String>,
    },
    /// Opaque object member or spread. Encode skips it; transform needs the
    /// span to tell which source spread it came from.
    Open { span: Span, kind: OpenSpreadKind },
    /// Dynamic `...(a || b)` or `...(a ?? b)` with a known fallback. Transform
    /// bails; encode merges the fallback.
    OpenWithFallback {
        fallback: StyleTree,
        overridden: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenSpreadKind {
    Spread,
    Property,
}

impl StyleSpread {
    /// True for rewrite-critical open spreads.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self, Self::Open { .. } | Self::OpenWithFallback { .. })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ProjectionRetention {
    Retain,
    Discard,
}

/// Project one optional style tree and retain it only when transform needs it.
#[must_use]
pub(crate) fn project_style(
    tree: Option<StyleTree>,
    retention: ProjectionRetention,
) -> (Option<Literal>, Option<StyleTree>) {
    let css_is_conditional = tree.as_ref().is_some_and(css_prop_may_fall_through);
    let (mut data, tree) = match retention {
        ProjectionRetention::Retain => (tree.as_ref().and_then(project_literal), tree),
        // PERF(port): normal extraction can move owned strings into `Literal`.
        ProjectionRetention::Discard => (tree.and_then(into_project_literal), None),
    };
    if css_is_conditional && let Some(Literal::Object(entries)) = &mut data {
        for (key, value) in entries {
            if key == "css" {
                *value = std::mem::replace(value, Literal::Null).or_absent();
            }
        }
    }
    (data, tree)
}

fn css_prop_may_fall_through(tree: &StyleTree) -> bool {
    let StyleTree::Object(object) = tree else {
        return false;
    };
    object
        .entries
        .iter()
        .any(|(key, value)| key == "css" && may_fall_through(value))
        || object.spreads.iter().any(|spread| match spread {
            StyleSpread::Ternary {
                consequent,
                alternate,
                ..
            } => sets_css_prop(consequent) || sets_css_prop(alternate),
            StyleSpread::And { value, .. }
            | StyleSpread::OpenWithFallback {
                fallback: value, ..
            } => sets_css_prop(value),
            StyleSpread::Open { .. } => false,
        })
}

fn may_fall_through(tree: &StyleTree) -> bool {
    match tree {
        StyleTree::And { .. } => true,
        StyleTree::OpenWithFallback { .. } | StyleTree::Ternary { .. } | StyleTree::Branches(_) => {
            !always_overrides(tree)
        }
        StyleTree::Object(object) => {
            has_conditional_spread(object)
                || object
                    .entries
                    .iter()
                    .any(|(_, value)| may_fall_through(value))
        }
        StyleTree::Array(items) => items.iter().any(may_fall_through),
        _ => false,
    }
}

#[must_use]
pub fn always_overrides(value: &StyleTree) -> bool {
    match value {
        StyleTree::String(_)
        | StyleTree::Number(_)
        | StyleTree::Bool(_)
        | StyleTree::Token { .. } => true,
        StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } => always_overrides(consequent) && always_overrides(alternate),
        StyleTree::Branches(items) => items.iter().all(always_overrides),
        StyleTree::OpenWithFallback { fallback, .. } => always_overrides(fallback),
        _ => false,
    }
}

fn sets_css_prop(tree: &StyleTree) -> bool {
    project_literal(tree).is_some_and(|value| {
        value.runtime_values().into_iter().any(|value| {
            matches!(value, Literal::Object(entries) if entries.iter().any(|(key, _)| key == "css"))
        })
    })
}

/// Project positional style arguments and retain their trees only for transform.
#[must_use]
pub(crate) fn project_style_args(
    trees: Vec<Option<StyleTree>>,
    retention: ProjectionRetention,
) -> (Vec<Option<Literal>>, Vec<Option<StyleTree>>) {
    match retention {
        ProjectionRetention::Retain => (
            trees
                .iter()
                .map(|tree| tree.as_ref().and_then(project_literal))
                .collect(),
            trees,
        ),
        ProjectionRetention::Discard => (
            trees
                .into_iter()
                .map(|tree| tree.and_then(into_project_literal))
                .collect(),
            Vec::new(),
        ),
    }
}

/// Project a `StyleTree` to a [`Literal`] with today's encode semantics.
#[must_use]
pub fn project_literal(tree: &StyleTree) -> Option<Literal> {
    match tree {
        StyleTree::String(s) => Some(Literal::String(s.clone())),
        StyleTree::Number(n) => Some(Literal::Number(*n)),
        StyleTree::Bool(b) => Some(Literal::Bool(*b)),
        StyleTree::Null => Some(Literal::Null),
        StyleTree::Token { path, value } => Some(Literal::Token {
            path: path.clone(),
            value: value.clone(),
        }),
        StyleTree::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(finish_array_item(
                    item.may_be_absent(),
                    project_literal(item),
                ));
            }
            Some(Literal::Array(out))
        }
        StyleTree::Open { .. } => None,
        StyleTree::OpenWithFallback { fallback, .. } => project_literal(fallback),
        StyleTree::And { value, .. } => project_literal(value),
        StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } => pandacss_literal::merge_optional_branches(
            project_literal(consequent),
            project_literal(alternate),
        ),
        StyleTree::Branches(items) => {
            finish_branches(items.len(), items.iter().map(project_literal))
        }
        StyleTree::Object(obj) => finish_object(
            obj.entries.len(),
            ObjectInput::from_lengths(obj.entries.len(), obj.spreads.len()),
            obj.entries
                .iter()
                .map(|(key, value)| (key.clone(), project_literal(value))),
            obj.spreads.iter().map(project_spread),
        ),
    }
}

/// Project a `StyleTree` that is no longer needed, reusing its owned strings.
#[must_use]
pub(crate) fn into_project_literal(tree: StyleTree) -> Option<Literal> {
    match tree {
        StyleTree::String(s) => Some(Literal::String(s)),
        StyleTree::Number(n) => Some(Literal::Number(n)),
        StyleTree::Bool(b) => Some(Literal::Bool(b)),
        StyleTree::Null => Some(Literal::Null),
        StyleTree::Token { path, value } => Some(Literal::Token { path, value }),
        StyleTree::Array(items) => Some(Literal::Array(
            items
                .into_iter()
                .map(|item| finish_array_item(item.may_be_absent(), into_project_literal(item)))
                .collect(),
        )),
        StyleTree::Open { .. } => None,
        StyleTree::OpenWithFallback {
            fallback: inner, ..
        }
        | StyleTree::And { value: inner, .. } => into_project_literal(*inner),
        StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } => pandacss_literal::merge_optional_branches(
            into_project_literal(*consequent),
            into_project_literal(*alternate),
        ),
        StyleTree::Branches(items) => {
            let capacity = items.len();
            finish_branches(capacity, items.into_iter().map(into_project_literal))
        }
        StyleTree::Object(obj) => {
            let StyleObject { entries, spreads } = obj;
            let input = ObjectInput::from_lengths(entries.len(), spreads.len());
            finish_object(
                entries.len(),
                input,
                entries
                    .into_iter()
                    .map(|(key, value)| (key, into_project_literal(value))),
                spreads.into_iter().map(into_project_spread),
            )
        }
    }
}

fn finish_array_item(may_be_absent: bool, projected: Option<Literal>) -> Literal {
    match projected {
        Some(layer @ (Literal::Object(_) | Literal::Array(_))) if may_be_absent => {
            layer.or_absent()
        }
        projected => projected.unwrap_or(Literal::Null),
    }
}

fn finish_branches(
    capacity: usize,
    projected: impl IntoIterator<Item = Option<Literal>>,
) -> Option<Literal> {
    let mut out = Vec::with_capacity(capacity);
    out.extend(projected.into_iter().flatten());
    match out.len() {
        0 => None,
        1 => out.pop(),
        _ if out[1..].iter().all(|item| item == &out[0]) => Some(out.swap_remove(0)),
        _ => Some(Literal::Conditional(out)),
    }
}

enum ProjectedSpread {
    Conditional(Option<Literal>, Option<Literal>),
    Open,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ObjectInput {
    Empty,
    NonEmpty,
}

impl ObjectInput {
    const fn from_lengths(entries: usize, spreads: usize) -> Self {
        if entries == 0 && spreads == 0 {
            Self::Empty
        } else {
            Self::NonEmpty
        }
    }
}

fn project_spread(spread: &StyleSpread) -> ProjectedSpread {
    match spread {
        StyleSpread::Ternary {
            consequent,
            alternate,
            ..
        } => ProjectedSpread::Conditional(project_literal(consequent), project_literal(alternate)),
        StyleSpread::And { value, .. }
        | StyleSpread::OpenWithFallback {
            fallback: value, ..
        } => ProjectedSpread::Conditional(project_literal(value), None),
        StyleSpread::Open { .. } => ProjectedSpread::Open,
    }
}

fn into_project_spread(spread: StyleSpread) -> ProjectedSpread {
    match spread {
        StyleSpread::Ternary {
            consequent,
            alternate,
            ..
        } => ProjectedSpread::Conditional(
            into_project_literal(consequent),
            into_project_literal(alternate),
        ),
        StyleSpread::And { value, .. }
        | StyleSpread::OpenWithFallback {
            fallback: value, ..
        } => ProjectedSpread::Conditional(into_project_literal(value), None),
        StyleSpread::Open { .. } => ProjectedSpread::Open,
    }
}

fn finish_object(
    entry_capacity: usize,
    input: ObjectInput,
    source_entries: impl IntoIterator<Item = (String, Option<Literal>)>,
    spreads: impl IntoIterator<Item = ProjectedSpread>,
) -> Option<Literal> {
    let mut projected_any = false;
    let mut entries = Vec::with_capacity(entry_capacity);

    for (key, projected) in source_entries {
        if let Some(lit) = projected {
            projected_any = true;
            Literal::upsert_object_entry(&mut entries, key, lit);
        }
    }

    let mut spread_conditions = Vec::new();
    for spread in spreads {
        match spread {
            ProjectedSpread::Conditional(consequent, alternate) => {
                for lit in [consequent, alternate].into_iter().flatten() {
                    projected_any = true;
                    lit.combine_object_branches(&mut spread_conditions);
                }
            }
            ProjectedSpread::Open => {}
        }
    }

    for (key, value) in spread_conditions {
        Literal::combine_object_entry(&mut entries, key, value);
    }

    if entries.is_empty() && input == ObjectInput::NonEmpty && !projected_any {
        None
    } else {
        Some(Literal::Object(entries))
    }
}

/// Build a `StyleTree` from an Oxc expression (sole folder for style objects).
#[must_use]
pub(crate) fn expression_to_style_tree(
    expr: &Expression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    fold_expression_style_tree(expr, resolver)
        .map(|tree| tree.anchor_open(span_from_oxc(expr.span())))
}

fn fold_expression_style_tree(
    expr: &Expression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    match expr {
        Expression::ParenthesizedExpression(p) => expression_to_style_tree(&p.expression, resolver),
        Expression::TSAsExpression(e) => expression_to_style_tree(&e.expression, resolver),
        Expression::TSSatisfiesExpression(e) => expression_to_style_tree(&e.expression, resolver),
        Expression::TSNonNullExpression(e) => expression_to_style_tree(&e.expression, resolver),
        Expression::TSTypeAssertion(e) => expression_to_style_tree(&e.expression, resolver),
        Expression::TSInstantiationExpression(e) => {
            expression_to_style_tree(&e.expression, resolver)
        }

        Expression::ConditionalExpression(c) => {
            if let Some(truthy) = decided_truthiness(&c.test, resolver) {
                return if truthy {
                    expression_to_style_tree(&c.consequent, resolver)
                } else {
                    expression_to_style_tree(&c.alternate, resolver)
                };
            }
            let consequent = expression_to_style_tree(&c.consequent, resolver)
                .unwrap_or_else(|| StyleTree::open_at(&c.consequent));
            let alternate = expression_to_style_tree(&c.alternate, resolver)
                .unwrap_or_else(|| StyleTree::open_at(&c.alternate));
            if matches!(
                (&consequent, &alternate),
                (StyleTree::Open { .. }, StyleTree::Open { .. })
            ) {
                return None;
            }
            Some(StyleTree::Ternary {
                test: span_from_oxc(c.test.span()),
                consequent: Box::new(consequent),
                alternate: Box::new(alternate),
            })
        }

        Expression::LogicalExpression(l) => {
            if let Some(left) = expression_to_literal(&l.left, resolver) {
                match logical_uses_right(l.operator, &left) {
                    Some(true) => return expression_to_style_tree(&l.right, resolver),
                    Some(false) => return Some(literal_to_style_tree(left)),
                    None if l.operator != LogicalOperator::And => {
                        let mut branches = left
                            .values_kept_by_default(l.operator == LogicalOperator::Coalesce)
                            .into_iter()
                            .cloned()
                            .map(literal_to_style_tree)
                            .collect::<Vec<_>>();
                        branches.extend(expression_to_style_tree(&l.right, resolver));
                        return Some(StyleTree::Branches(branches));
                    }
                    None => {}
                }
            }
            // Dynamic left: And keeps right for encode+transform; Or/?? →
            // OpenWithFallback(right) when the right folds (encode peels; transform bails).
            match l.operator {
                LogicalOperator::And => {
                    let value = expression_to_style_tree(&l.right, resolver)?;
                    Some(StyleTree::And {
                        test: span_from_oxc(l.left.span()),
                        value: Box::new(value),
                    })
                }
                LogicalOperator::Or | LogicalOperator::Coalesce => {
                    let span = span_from_oxc(l.span);
                    Some(match expression_to_style_tree(&l.right, resolver) {
                        Some(right) => StyleTree::OpenWithFallback {
                            span,
                            fallback: Box::new(right),
                        },
                        None => StyleTree::Open { span },
                    })
                }
            }
        }

        Expression::ObjectExpression(obj) => object_to_style_tree(obj, resolver),
        Expression::ArrayExpression(arr) => array_to_style_tree(arr, resolver),

        Expression::Identifier(ident) => resolver
            .and_then(|r| r.resolve_identifier_style_tree(ident))
            .or_else(|| expression_to_literal(expr, resolver).map(literal_to_style_tree)),

        Expression::CallExpression(call) => {
            if let Some(r) = resolver
                && let Some(tree) = r
                    .resolve_css_value_factory_style_tree(call)
                    .or_else(|| r.resolve_conditional_imported_raw_style_tree(call))
                    .or_else(|| r.resolve_raw_style_call_style_tree(call))
            {
                Some(tree)
            } else {
                expression_to_literal(expr, resolver).map(literal_to_style_tree)
            }
        }

        Expression::StaticMemberExpression(member) => static_member_to_style_tree(member, resolver),
        Expression::ComputedMemberExpression(member) => {
            computed_member_to_style_tree(member, resolver)
        }
        Expression::ChainExpression(chain) => chain_to_style_tree(chain, resolver),
        Expression::TemplateLiteral(_) | Expression::TaggedTemplateExpression(_) => {
            template_to_style_tree(expr, resolver)
        }

        _ => expression_to_literal(expr, resolver).map(literal_to_style_tree),
    }
}

fn template_to_style_tree(
    expr: &Expression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    let value = expression_to_literal(expr, resolver)?;
    let conditional = value.has_conditional();
    let tree = literal_to_style_tree(value);
    Some(if conditional {
        StyleTree::OpenWithFallback {
            span: span_from_oxc(expr.span()),
            fallback: Box::new(tree),
        }
    } else {
        tree
    })
}

fn static_member_to_style_tree(
    member: &StaticMemberExpression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    let object = expression_to_style_tree(&member.object, resolver)?;
    lookup_style_member(&object, member.property.name.as_str())
}

fn computed_member_to_style_tree(
    member: &ComputedMemberExpression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    let object = expression_to_style_tree(&member.object, resolver)?;
    let key_literal = expression_to_literal(&member.expression, resolver)?;
    let key = key_literal.to_property_key()?;
    lookup_style_member(&object, &key)
}

fn chain_to_style_tree(
    chain: &ChainExpression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    match &chain.expression {
        ChainElement::StaticMemberExpression(member) => {
            static_member_to_style_tree(member, resolver)
        }
        ChainElement::ComputedMemberExpression(member) => {
            computed_member_to_style_tree(member, resolver)
        }
        ChainElement::TSNonNullExpression(e) => expression_to_style_tree(&e.expression, resolver),
        ChainElement::CallExpression(_) | ChainElement::PrivateFieldExpression(_) => None,
    }
}

pub(crate) fn lookup_style_member(object: &StyleTree, key: &str) -> Option<StyleTree> {
    match object {
        StyleTree::Object(obj) => obj
            .entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone()),
        StyleTree::Array(items) => {
            let idx = key.parse::<usize>().ok()?;
            items.get(idx).cloned()
        }
        StyleTree::OpenWithFallback { span, fallback } => {
            lookup_style_member(fallback, key).map(|member| StyleTree::OpenWithFallback {
                span: *span,
                fallback: Box::new(member),
            })
        }
        _ => None,
    }
}

fn array_to_style_tree(
    arr: &ArrayExpression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    let mut items = Vec::with_capacity(arr.elements.len());
    for element in &arr.elements {
        match element {
            ArrayExpressionElement::Elision(_) => items.push(StyleTree::Null),
            ArrayExpressionElement::SpreadElement(spread) => {
                let Some(StyleTree::Array(inner)) =
                    expression_to_style_tree(&spread.argument, resolver)
                else {
                    return None;
                };
                items.extend(inner);
            }
            element => {
                let expr = element.as_expression()?;
                // Projection keeps breakpoint arity; transform must retain unknown slots.
                items.push(
                    expression_to_style_tree(expr, resolver)
                        .unwrap_or_else(|| StyleTree::open_at(expr)),
                );
            }
        }
    }
    Some(StyleTree::Array(items))
}

fn object_to_style_tree(
    obj: &ObjectExpression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    let mut entries: Vec<(String, StyleTree)> = Vec::with_capacity(obj.properties.len());
    let mut spreads: Vec<StyleSpread> = Vec::new();

    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(prop) => {
                let Some(key) = property_key_to_string(&prop.key, prop.computed, resolver) else {
                    spreads.push(StyleSpread::Open {
                        span: span_from_oxc(prop.span),
                        kind: OpenSpreadKind::Property,
                    });
                    continue;
                };
                mark_spreads_overridden(&mut spreads, &key);
                if key == "defaultProps"
                    && let Some(value) = fold_default_props_property(prop, resolver)
                {
                    upsert_style_entry(&mut entries, key, value);
                    continue;
                }
                if prop.method || prop.kind != PropertyKind::Init {
                    spreads.push(StyleSpread::Open {
                        span: span_from_oxc(prop.span),
                        kind: OpenSpreadKind::Property,
                    });
                    continue;
                }
                match expression_to_style_tree(&prop.value, resolver) {
                    Some(value) => upsert_style_entry(&mut entries, key, value),
                    None => {
                        upsert_open_style_entry(
                            &mut entries,
                            key,
                            span_from_oxc(prop.value.span()),
                        );
                    }
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                push_style_spread(&mut entries, &mut spreads, &spread.argument, resolver);
            }
        }
    }

    if entries.is_empty() && spreads.is_empty() && !obj.properties.is_empty() {
        return None;
    }
    Some(StyleTree::Object(StyleObject { entries, spreads }))
}

/// Fold `defaultProps` when it is a static object or a zero-arg callable.
fn fold_default_props_property(
    prop: &ObjectProperty<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<StyleTree> {
    if prop.kind == PropertyKind::Set {
        return None;
    }
    if is_callable_default_props(prop) {
        return fold_accessor_expr(&prop.value, resolver).map(literal_to_style_tree);
    }
    expression_to_style_tree(&prop.value, resolver)
        .or_else(|| fold_accessor_expr(&prop.value, resolver).map(literal_to_style_tree))
}

fn is_callable_default_props(prop: &ObjectProperty<'_>) -> bool {
    if prop.method || prop.kind == PropertyKind::Get {
        return true;
    }
    matches!(
        prop.value.get_inner_expression(),
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
}

fn push_style_spread(
    entries: &mut Vec<(String, StyleTree)>,
    spreads: &mut Vec<StyleSpread>,
    argument: &Expression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) {
    // Before `get_inner_expression`, so it lines up with `ExpressionFacts::span`.
    let open_span = span_from_oxc(argument.span());
    let argument = argument.get_inner_expression();
    match argument {
        Expression::ConditionalExpression(c) => {
            if let Some(truthy) = decided_truthiness(&c.test, resolver) {
                let branch = if truthy { &c.consequent } else { &c.alternate };
                merge_static_spread_object(entries, spreads, branch, resolver);
                return;
            }
            let consequent = expression_to_style_tree(&c.consequent, resolver)
                .unwrap_or_else(|| StyleTree::open_at(&c.consequent));
            let alternate = expression_to_style_tree(&c.alternate, resolver)
                .unwrap_or_else(|| StyleTree::open_at(&c.alternate));
            spreads.push(StyleSpread::Ternary {
                test: span_from_oxc(c.test.span()),
                consequent,
                alternate,
                overridden: Vec::new(),
            });
        }
        Expression::LogicalExpression(l) => {
            if let Some(use_right) = expression_to_literal(&l.left, resolver)
                .and_then(|left| logical_uses_right(l.operator, &left))
            {
                if use_right {
                    merge_static_spread_object(entries, spreads, &l.right, resolver);
                } else if l.operator != LogicalOperator::And {
                    merge_static_spread_object(entries, spreads, &l.left, resolver);
                }
                return;
            }
            match l.operator {
                LogicalOperator::And => {
                    let value = expression_to_style_tree(&l.right, resolver)
                        .unwrap_or_else(|| StyleTree::open_at(&l.right));
                    spreads.push(StyleSpread::And {
                        test: span_from_oxc(l.left.span()),
                        value,
                        overridden: Vec::new(),
                    });
                }
                LogicalOperator::Or | LogicalOperator::Coalesce => {
                    match expression_to_style_tree(&l.right, resolver) {
                        Some(fallback) => {
                            spreads.push(StyleSpread::OpenWithFallback {
                                fallback,
                                overridden: Vec::new(),
                            });
                        }
                        None => spreads.push(StyleSpread::Open {
                            span: open_span,
                            kind: OpenSpreadKind::Spread,
                        }),
                    }
                }
            }
        }
        _ => match expression_to_style_tree(argument, resolver) {
            Some(StyleTree::Object(inner)) => {
                for (k, v) in inner.entries {
                    mark_spreads_overridden(spreads, &k);
                    upsert_style_entry(entries, k, v);
                }
                spreads.extend(inner.spreads);
            }
            Some(StyleTree::Open { .. }) | None => spreads.push(StyleSpread::Open {
                span: open_span,
                kind: OpenSpreadKind::Spread,
            }),
            Some(StyleTree::OpenWithFallback { fallback, .. }) => {
                spreads.push(StyleSpread::OpenWithFallback {
                    fallback: *fallback,
                    overridden: Vec::new(),
                });
            }
            // Ignore known non-object values. Keep unknown expressions opaque
            // so transforms preserve their evaluation.
            Some(_) => {}
        },
    }
}

fn merge_static_spread_object(
    entries: &mut Vec<(String, StyleTree)>,
    spreads: &mut Vec<StyleSpread>,
    expr: &Expression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) {
    if let Some(StyleTree::Object(inner)) = expression_to_style_tree(expr, resolver) {
        for (k, v) in inner.entries {
            mark_spreads_overridden(spreads, &k);
            upsert_style_entry(entries, k, v);
        }
        spreads.extend(inner.spreads);
    } else if let Some(Literal::Object(inner)) = expression_to_literal(expr, resolver) {
        for (k, v) in inner {
            mark_spreads_overridden(spreads, &k);
            upsert_style_entry(entries, k, literal_to_style_tree(v));
        }
    }
}

fn mark_spreads_overridden(spreads: &mut [StyleSpread], key: &str) {
    for spread in spreads {
        let overridden = match spread {
            StyleSpread::Ternary { overridden, .. }
            | StyleSpread::And { overridden, .. }
            | StyleSpread::OpenWithFallback { overridden, .. } => overridden,
            StyleSpread::Open { .. } => continue,
        };
        if !overridden.iter().any(|existing| existing == key) {
            overridden.push(key.to_owned());
        }
    }
}

fn upsert_style_entry(entries: &mut Vec<(String, StyleTree)>, key: String, value: StyleTree) {
    if let Some(entry) = entries.iter_mut().find(|(existing, _)| existing == &key) {
        entry.1 = match entry.1.open_span() {
            Some(span) => StyleTree::OpenWithFallback {
                span,
                fallback: Box::new(value),
            },
            None => value,
        };
    } else {
        entries.push((key, value));
    }
}

fn upsert_open_style_entry(entries: &mut Vec<(String, StyleTree)>, key: String, span: Span) {
    if let Some(entry) = entries.iter_mut().find(|(existing, _)| existing == &key) {
        if !entry.1.is_open() {
            let fallback = std::mem::replace(&mut entry.1, StyleTree::Open { span });
            entry.1 = StyleTree::OpenWithFallback {
                span,
                fallback: Box::new(fallback),
            };
        }
    } else {
        entries.push((key, StyleTree::Open { span }));
    }
}

pub(crate) fn literal_to_style_tree(lit: Literal) -> StyleTree {
    match lit {
        Literal::String(s) => StyleTree::String(s),
        Literal::Number(n) => StyleTree::Number(n),
        Literal::Bool(b) => StyleTree::Bool(b),
        Literal::Null => StyleTree::Null,
        Literal::Token { path, value } => StyleTree::Token { path, value },
        Literal::Array(items) => {
            StyleTree::Array(items.into_iter().map(literal_to_style_tree).collect())
        }
        Literal::Object(entries) => StyleTree::Object(StyleObject {
            entries: entries
                .into_iter()
                .map(|(k, v)| (k, literal_to_style_tree(v)))
                .collect(),
            spreads: Vec::new(),
        }),
        // No local test span (cross-file / Literal rehydrate) — encode keeps branches.
        Literal::Conditional(branches) => {
            StyleTree::Branches(branches.into_iter().map(literal_to_style_tree).collect())
        }
    }
}

/// Build a `StyleTree` object from JSX attributes (parallel to literal merge).
#[must_use]
pub(crate) fn jsx_attributes_to_style_tree(
    attributes: &[oxc_ast::ast::JSXAttributeItem<'_>],
    resolver: Option<&Resolver<'_, '_>>,
    jsx: &crate::JsxExtractionConfig,
    tag_name: &str,
) -> Option<StyleTree> {
    use oxc_ast::ast::{JSXAttributeName, JSXAttributeValue, JSXExpression};

    let mut entries: Vec<(String, StyleTree)> = Vec::with_capacity(attributes.len());
    let mut spreads: Vec<StyleSpread> = Vec::new();

    for item in attributes {
        match item {
            oxc_ast::ast::JSXAttributeItem::Attribute(attr) => {
                let JSXAttributeName::Identifier(name) = &attr.name else {
                    continue;
                };
                let key = name.name.as_str();
                if !jsx.should_extract_prop(tag_name, key) {
                    continue;
                }
                let value = match attr.value.as_ref() {
                    None => StyleTree::Bool(true),
                    Some(JSXAttributeValue::StringLiteral(s)) => StyleTree::String(
                        pandacss_shared::sanitize_style_value(&s.value).into_owned(),
                    ),
                    Some(JSXAttributeValue::ExpressionContainer(container)) => {
                        match &container.expression {
                            JSXExpression::EmptyExpression(_) => continue,
                            other => {
                                let Some(expr) = other.as_expression() else {
                                    continue;
                                };
                                expression_to_style_tree(expr, resolver)
                                    .unwrap_or_else(|| StyleTree::open_at(expr))
                            }
                        }
                    }
                    Some(JSXAttributeValue::Element(_) | JSXAttributeValue::Fragment(_)) => {
                        continue;
                    }
                };
                mark_spreads_overridden(&mut spreads, key);
                upsert_style_entry(&mut entries, key.to_owned(), value);
            }
            oxc_ast::ast::JSXAttributeItem::SpreadAttribute(spread) => {
                let before = spreads.len();
                push_style_spread(&mut entries, &mut spreads, &spread.argument, resolver);
                // Filter spread keys through jsx.should_extract_prop for ternary/and arms.
                for spread in &mut spreads[before..] {
                    filter_spread_props(spread, jsx, tag_name);
                }
            }
        }
    }

    // Static spreads merge into `entries`, so apply the component prop policy
    // after all source-order merges.
    entries.retain(|(key, _)| jsx.should_extract_prop(tag_name, key));

    if entries.is_empty() && spreads.is_empty() {
        return None;
    }
    Some(StyleTree::Object(StyleObject { entries, spreads }))
}

fn filter_spread_props(spread: &mut StyleSpread, jsx: &crate::JsxExtractionConfig, tag_name: &str) {
    retain_spread_props(spread, &|key| jsx.should_extract_prop(tag_name, key));
}

/// Keeps only the props `keep` accepts, in direct entries and spread arms.
pub(crate) fn retain_style_tree_props(tree: &mut StyleTree, keep: &impl Fn(&str) -> bool) {
    if let StyleTree::Object(obj) = tree {
        obj.entries.retain(|(key, _)| keep(key));
        for spread in &mut obj.spreads {
            retain_spread_props(spread, keep);
        }
    }
}

fn retain_spread_props(spread: &mut StyleSpread, keep: &impl Fn(&str) -> bool) {
    match spread {
        StyleSpread::Ternary {
            consequent,
            alternate,
            ..
        } => {
            retain_object_props(consequent, keep);
            retain_object_props(alternate, keep);
        }
        StyleSpread::And { value, .. }
        | StyleSpread::OpenWithFallback {
            fallback: value, ..
        } => {
            retain_object_props(value, keep);
        }
        StyleSpread::Open { .. } => {}
    }
}

fn retain_object_props(tree: &mut StyleTree, keep: &impl Fn(&str) -> bool) {
    if let StyleTree::Object(obj) = tree {
        obj.entries.retain(|(key, _)| keep(key));
    }
}

/// `StyleTree` from a props object expression (React runtime `jsx(Tag, props)`).
#[must_use]
pub(crate) fn props_expression_to_style_tree(
    props: &Expression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
    jsx: &crate::JsxExtractionConfig,
    tag_name: &str,
) -> Option<StyleTree> {
    let mut tree = expression_to_style_tree(props, resolver)?;
    if let StyleTree::Object(obj) = &mut tree {
        obj.entries.retain(|(key, _)| {
            !is_react_runtime_only_prop(key) && jsx.should_extract_prop(tag_name, key)
        });
        for spread in &mut obj.spreads {
            filter_spread_props(spread, jsx, tag_name);
            filter_react_runtime_props_in_spread(spread);
        }
    }
    Some(tree)
}

fn is_react_runtime_only_prop(key: &str) -> bool {
    matches!(key, "children" | "key" | "ref")
}

fn filter_react_runtime_props_in_spread(spread: &mut StyleSpread) {
    match spread {
        StyleSpread::Ternary {
            consequent,
            alternate,
            ..
        } => {
            filter_react_runtime_props_in_tree(consequent);
            filter_react_runtime_props_in_tree(alternate);
        }
        StyleSpread::And { value, .. }
        | StyleSpread::OpenWithFallback {
            fallback: value, ..
        } => {
            filter_react_runtime_props_in_tree(value);
        }
        StyleSpread::Open { .. } => {}
    }
}

fn filter_react_runtime_props_in_tree(tree: &mut StyleTree) {
    if let StyleTree::Object(obj) = tree {
        obj.entries
            .retain(|(key, _)| !is_react_runtime_only_prop(key));
        for spread in &mut obj.spreads {
            filter_react_runtime_props_in_spread(spread);
        }
    }
}

// === Structural Queries ===

/// True when `StyleTree` carries finite conditionals that transform should lower.
#[must_use]
pub fn style_tree_has_rewrite_sites(tree: &StyleTree) -> bool {
    match tree {
        StyleTree::Ternary { .. } | StyleTree::And { .. } => true,
        StyleTree::Object(obj) => {
            obj.spreads
                .iter()
                .any(|s| matches!(s, StyleSpread::Ternary { .. } | StyleSpread::And { .. }))
                || obj
                    .entries
                    .iter()
                    .any(|(_, v)| style_tree_has_rewrite_sites(v))
        }
        StyleTree::Array(items) | StyleTree::Branches(items) => {
            items.iter().any(style_tree_has_rewrite_sites)
        }
        StyleTree::Open { .. }
        | StyleTree::OpenWithFallback { .. }
        | StyleTree::String(_)
        | StyleTree::Number(_)
        | StyleTree::Bool(_)
        | StyleTree::Null
        | StyleTree::Token { .. } => false,
    }
}

/// True when a conditional spread arm contains another runtime branch.
#[must_use]
pub fn has_nested_spread_branches(tree: &StyleTree) -> bool {
    match tree {
        StyleTree::Object(object) => {
            object.spreads.iter().any(|spread| match spread {
                StyleSpread::Ternary {
                    consequent,
                    alternate,
                    ..
                } => {
                    style_tree_has_runtime_branch(consequent)
                        || style_tree_has_runtime_branch(alternate)
                }
                StyleSpread::And { value, .. } => style_tree_has_runtime_branch(value),
                _ => false,
            }) || object
                .entries
                .iter()
                .any(|(_, value)| has_nested_spread_branches(value))
        }
        StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } => has_nested_spread_branches(consequent) || has_nested_spread_branches(alternate),
        StyleTree::And { value, .. } => has_nested_spread_branches(value),
        StyleTree::Array(items) | StyleTree::Branches(items) => {
            items.iter().any(has_nested_spread_branches)
        }
        _ => false,
    }
}

/// Property logical values retain the unknown falsy value of their test.
#[must_use]
pub fn style_tree_has_value_and(tree: &StyleTree) -> bool {
    match tree {
        StyleTree::And { .. } => true,
        StyleTree::Object(object) => {
            object
                .entries
                .iter()
                .any(|(_, value)| style_tree_has_value_and(value))
                || object.spreads.iter().any(|spread| match spread {
                    StyleSpread::Ternary {
                        consequent,
                        alternate,
                        ..
                    } => {
                        style_tree_has_value_and(consequent) || style_tree_has_value_and(alternate)
                    }
                    StyleSpread::And { value, .. } => style_tree_has_value_and(value),
                    _ => false,
                })
        }
        StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } => style_tree_has_value_and(consequent) || style_tree_has_value_and(alternate),
        StyleTree::Array(items) | StyleTree::Branches(items) => {
            items.iter().any(style_tree_has_value_and)
        }
        _ => false,
    }
}

/// Carries something only the runtime can resolve: an open leaf, spread, or value.
#[must_use]
pub fn style_tree_is_open(tree: &StyleTree) -> bool {
    style_tree_has_open_value(tree)
}

/// True for open spreads; open property values are handled separately.
#[must_use]
pub fn style_tree_has_open_spread(tree: &StyleTree) -> bool {
    match tree {
        StyleTree::Object(obj) => {
            obj.spreads.iter().any(StyleSpread::is_open)
                || obj
                    .entries
                    .iter()
                    .any(|(_, v)| style_tree_has_open_spread(v))
        }
        StyleTree::Array(items) | StyleTree::Branches(items) => {
            items.iter().any(style_tree_has_open_spread)
        }
        StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } => style_tree_has_open_spread(consequent) || style_tree_has_open_spread(alternate),
        StyleTree::And { value, .. } => style_tree_has_open_spread(value),
        StyleTree::Open { .. }
        | StyleTree::OpenWithFallback { .. }
        | StyleTree::String(_)
        | StyleTree::Number(_)
        | StyleTree::Bool(_)
        | StyleTree::Null
        | StyleTree::Token { .. } => false,
    }
}

/// True when the tree contains a branch only the runtime can decide.
///
/// Callers that collapse a whole call to one value — pattern calls, which emit
/// a single class string or a single object — can't express a branch, so they
/// have to leave the call to the runtime.
#[must_use]
pub fn style_tree_has_runtime_branch(tree: &StyleTree) -> bool {
    match tree {
        StyleTree::Ternary { .. } | StyleTree::And { .. } | StyleTree::Branches(_) => true,
        StyleTree::Object(obj) => {
            obj.spreads.iter().any(|spread| {
                matches!(
                    spread,
                    StyleSpread::Ternary { .. } | StyleSpread::And { .. }
                )
            }) || obj
                .entries
                .iter()
                .any(|(_, v)| style_tree_has_runtime_branch(v))
        }
        StyleTree::Array(items) => items.iter().any(style_tree_has_runtime_branch),
        StyleTree::Open { .. }
        | StyleTree::OpenWithFallback { .. }
        | StyleTree::String(_)
        | StyleTree::Number(_)
        | StyleTree::Bool(_)
        | StyleTree::Null
        | StyleTree::Token { .. } => false,
    }
}

#[must_use]
pub fn style_tree_depends_on_condition(tree: &StyleTree) -> bool {
    match tree {
        StyleTree::Ternary { .. }
        | StyleTree::And { .. }
        | StyleTree::Branches(_)
        | StyleTree::OpenWithFallback { .. } => true,
        StyleTree::Object(object) => {
            has_conditional_spread(object)
                || object
                    .entries
                    .iter()
                    .any(|(_, value)| style_tree_depends_on_condition(value))
        }
        StyleTree::Array(items) => items.iter().any(style_tree_depends_on_condition),
        StyleTree::Open { .. }
        | StyleTree::String(_)
        | StyleTree::Number(_)
        | StyleTree::Bool(_)
        | StyleTree::Null
        | StyleTree::Token { .. } => false,
    }
}

#[must_use]
pub fn recipe_config_depends_on_condition(factory: &str, config: &StyleTree) -> bool {
    let StyleTree::Object(object) = config else {
        return style_tree_depends_on_condition(config);
    };
    has_conditional_spread(object)
        || object.entries.iter().any(|(key, value)| {
            (factory == "sva" || key != "base") && style_tree_depends_on_condition(value)
        })
}

fn has_conditional_spread(object: &StyleObject) -> bool {
    object
        .spreads
        .iter()
        .any(|spread| !matches!(spread, StyleSpread::Open { .. }))
}

/// True when any leaf/`Open` value is present (including property-level `||` / `??`).
#[must_use]
pub fn style_tree_has_open_value(tree: &StyleTree) -> bool {
    contains_open_values(tree, BranchScope::All)
}

/// True for open values in locally rewriteable branches; skips spanless alternatives.
#[must_use]
pub fn style_tree_has_open_local_value(tree: &StyleTree) -> bool {
    contains_open_values(tree, BranchScope::Local)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BranchScope {
    All,
    Local,
}

fn contains_open_values(tree: &StyleTree, scope: BranchScope) -> bool {
    match tree {
        StyleTree::Open { .. } | StyleTree::OpenWithFallback { .. } => true,
        StyleTree::Object(obj) => {
            obj.spreads.iter().any(|s| match s {
                StyleSpread::Open { .. } | StyleSpread::OpenWithFallback { .. } => true,
                StyleSpread::Ternary {
                    consequent,
                    alternate,
                    ..
                } => {
                    contains_open_values(consequent, scope)
                        || contains_open_values(alternate, scope)
                }
                StyleSpread::And { value, .. } => contains_open_values(value, scope),
            }) || obj
                .entries
                .iter()
                .any(|(_, v)| contains_open_values(v, scope))
        }
        StyleTree::Branches(_) if scope == BranchScope::Local => false,
        StyleTree::Array(items) | StyleTree::Branches(items) => {
            items.iter().any(|item| contains_open_values(item, scope))
        }
        StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } => contains_open_values(consequent, scope) || contains_open_values(alternate, scope),
        StyleTree::And { value, .. } => contains_open_values(value, scope),
        StyleTree::String(_)
        | StyleTree::Number(_)
        | StyleTree::Bool(_)
        | StyleTree::Null
        | StyleTree::Token { .. } => false,
    }
}

/// Walk a config object `StyleTree` for a named entry (e.g. cva `base`).
#[must_use]
pub fn style_tree_object_entry<'a>(tree: &'a StyleTree, key: &str) -> Option<&'a StyleTree> {
    let StyleTree::Object(obj) = tree else {
        return None;
    };
    obj.entries
        .iter()
        .find(|(entry_key, _)| entry_key == key)
        .map(|(_, value)| value)
}

fn decided_truthiness(test: &Expression<'_>, resolver: Option<&Resolver<'_, '_>>) -> Option<bool> {
    expression_to_literal(test, resolver)?.truthiness()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    fn fold_style(source: &str) -> Option<StyleTree> {
        let allocator = Allocator::default();
        let wrapped = format!("({source})");
        let source_type = SourceType::tsx();
        let ret = Parser::new(&allocator, &wrapped, source_type).parse();
        let stmt = ret.program.body.first()?;
        let oxc_ast::ast::Statement::ExpressionStatement(expr_stmt) = stmt else {
            return None;
        };
        expression_to_style_tree(&expr_stmt.expression, None)
    }

    fn assert_projection_equivalent(tree: StyleTree) {
        let borrowed = project_literal(&tree);
        assert_eq!(into_project_literal(tree), borrowed);
    }

    #[test]
    fn consuming_projection_matches_borrowed_projection() {
        for source in [
            "{ color: 'red', nested: { px: 4 }, values: ['a', unknown, 2] }",
            "{ color: cond ? 'red' : 'blue' }",
            "{ ...(cond ? { color: 'red' } : { color: 'blue' }), color: 'green' }",
            "{ ...(cond && { color: 'red' }), ...unknown, padding: maybe || '4' }",
            "{ ...(maybe || { margin: '2' }) }",
        ] {
            assert_projection_equivalent(fold_style(source).expect("tree"));
        }

        for tree in [
            StyleTree::Token {
                path: "colors.red".into(),
                value: "#f00".into(),
            },
            StyleTree::Branches(vec![
                StyleTree::String("red".into()),
                StyleTree::String("blue".into()),
            ]),
            StyleTree::Branches(vec![
                StyleTree::String("red".into()),
                StyleTree::String("red".into()),
                StyleTree::Open {
                    span: Span { start: 0, end: 1 },
                },
            ]),
            StyleTree::Object(StyleObject {
                entries: Vec::new(),
                spreads: vec![StyleSpread::And {
                    test: Span { start: 0, end: 1 },
                    value: StyleTree::String("red".into()),
                    overridden: Vec::new(),
                }],
            }),
            StyleTree::Object(StyleObject {
                entries: Vec::new(),
                spreads: vec![StyleSpread::Ternary {
                    test: Span { start: 0, end: 1 },
                    consequent: StyleTree::String("red".into()),
                    alternate: StyleTree::Open {
                        span: Span { start: 0, end: 1 },
                    },
                    overridden: Vec::new(),
                }],
            }),
            StyleTree::Object(StyleObject {
                entries: Vec::new(),
                spreads: vec![StyleSpread::OpenWithFallback {
                    fallback: StyleTree::String("red".into()),
                    overridden: Vec::new(),
                }],
            }),
            StyleTree::Object(StyleObject {
                entries: vec![(
                    "color".into(),
                    StyleTree::Open {
                        span: Span { start: 0, end: 1 },
                    },
                )],
                spreads: vec![StyleSpread::Open {
                    span: Span { start: 0, end: 1 },
                    kind: OpenSpreadKind::Spread,
                }],
            }),
        ] {
            assert_projection_equivalent(tree);
        }
    }

    #[test]
    fn equal_branches_keep_the_first_representation() {
        let tree = StyleTree::Branches(vec![StyleTree::Number(-0.0), StyleTree::Number(0.0)]);
        let Some(Literal::Number(value)) = into_project_literal(tree) else {
            panic!("expected number");
        };
        assert!(value.is_sign_negative());
    }

    #[test]
    fn project_literal_ternary_both_arms() {
        let tree = StyleTree::Ternary {
            test: Span { start: 0, end: 1 },
            consequent: Box::new(StyleTree::String("red".into())),
            alternate: Box::new(StyleTree::String("blue".into())),
        };
        assert_eq!(
            project_literal(&tree),
            Some(Literal::Conditional(vec![
                Literal::String("red".into()),
                Literal::String("blue".into()),
            ]))
        );
    }

    #[test]
    fn project_literal_ternary_open_arm_encode_lenient() {
        let tree = StyleTree::Ternary {
            test: Span { start: 0, end: 1 },
            consequent: Box::new(StyleTree::Number(1.0)),
            alternate: Box::new(StyleTree::Open {
                span: Span { start: 0, end: 1 },
            }),
        };
        assert_eq!(project_literal(&tree), Some(Literal::Number(1.0)));
    }

    #[test]
    fn project_literal_and_peels_value() {
        let tree = StyleTree::And {
            test: Span { start: 0, end: 1 },
            value: Box::new(StyleTree::String("red".into())),
        };
        assert_eq!(project_literal(&tree), Some(Literal::String("red".into())));
    }

    #[test]
    fn expression_to_style_tree_property_ternary() {
        let tree = fold_style("{ opacity: isHovered ? 1 : 0 }").expect("tree");
        let StyleTree::Object(obj) = tree else {
            panic!("expected object");
        };
        let (_, value) = obj.entries.iter().find(|(k, _)| k == "opacity").unwrap();
        let StyleTree::Ternary {
            consequent,
            alternate,
            ..
        } = value
        else {
            panic!("expected ternary");
        };
        assert_eq!(**consequent, StyleTree::Number(1.0));
        assert_eq!(**alternate, StyleTree::Number(0.0));
    }

    #[test]
    fn expression_to_style_tree_or_is_open_with_fallback() {
        let tree = fold_style("{ color: maybeColor || 'gray' }").expect("tree");
        let StyleTree::Object(obj) = tree else {
            panic!("expected object");
        };
        let (_, value) = obj.entries.iter().find(|(k, _)| k == "color").unwrap();
        assert_eq!(
            value,
            &StyleTree::OpenWithFallback {
                span: Span { start: 10, end: 30 },
                fallback: Box::new(StyleTree::String("gray".into())),
            }
        );
        assert_eq!(project_literal(value), Some(Literal::String("gray".into())));
    }

    #[test]
    fn project_literal_open_with_fallback_peels() {
        let tree = StyleTree::OpenWithFallback {
            span: Span { start: 0, end: 1 },
            fallback: Box::new(StyleTree::String("gray".into())),
        };
        assert_eq!(project_literal(&tree), Some(Literal::String("gray".into())));
    }

    #[test]
    fn project_literal_matches_object_to_literal_for_static() {
        let source = "{ color: 'red', fontSize: 12 }";
        let tree = fold_style(source).expect("tree");
        let projected = project_literal(&tree).expect("literal");
        let allocator = Allocator::default();
        let wrapped = format!("({source})");
        let ret = Parser::new(&allocator, &wrapped, SourceType::tsx()).parse();
        let oxc_ast::ast::Statement::ExpressionStatement(stmt) = &ret.program.body[0] else {
            panic!("expr");
        };
        let expected = expression_to_literal(&stmt.expression, None).expect("lit");
        assert_eq!(projected, expected);
    }
}
