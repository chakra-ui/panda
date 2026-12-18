use oxc_ast::ast::{
    Expression, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXOpeningElement,
    ObjectExpression, ObjectPropertyKind, PropertyKind,
};
use oxc_span::GetSpan;
use serde::Serialize;

use crate::literal::property_key_to_string;
use crate::source_refs::StyleSourceOwner;
use crate::{Resolver, Span, span_from_oxc};

/// A style object or JSX tag, with its members in source order.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StyleBlock {
    pub owner: StyleSourceOwner,
    pub path: Vec<String>,
    /// Inside the braces, or between the tag name and the closing `>`.
    pub inner: Span,
    pub members: Vec<StyleBlockMember>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StyleBlockMember {
    /// `None` for a spread, computed key or method: nothing may move past it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub span: Span,
}

pub(crate) fn collect_object_blocks(
    obj: &ObjectExpression<'_>,
    resolver: Option<&Resolver<'_, '_>>,
    owner: StyleSourceOwner,
    path: &mut Vec<String>,
    out: &mut Vec<StyleBlock>,
) {
    let members = obj
        .properties
        .iter()
        .map(|item| StyleBlockMember {
            name: object_member_name(item, resolver),
            span: span_from_oxc(item.span()),
        })
        .collect();

    out.push(StyleBlock {
        owner,
        path: path.clone(),
        inner: Span {
            start: obj.span.start + 1,
            end: obj.span.end.saturating_sub(1),
        },
        members,
    });

    for item in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = item else {
            continue;
        };
        let Some(name) = object_member_name(item, resolver) else {
            continue;
        };

        if let Expression::ObjectExpression(value) = prop.value.get_inner_expression() {
            path.push(name);
            collect_object_blocks(value, resolver, owner, path, out);
            path.pop();
        }
    }
}

pub(crate) fn collect_jsx_blocks(
    element: &JSXOpeningElement<'_>,
    resolver: Option<&Resolver<'_, '_>>,
    owner: StyleSourceOwner,
    out: &mut Vec<StyleBlock>,
) {
    let members = element
        .attributes
        .iter()
        .map(|item| StyleBlockMember {
            name: jsx_attribute_name(item).map(str::to_owned),
            span: span_from_oxc(item.span()),
        })
        .collect();

    out.push(StyleBlock {
        owner,
        path: Vec::new(),
        inner: Span {
            start: element.name.span().end,
            end: element.span.end.saturating_sub(1),
        },
        members,
    });

    for item in &element.attributes {
        let (Some(name), Some(value)) = (jsx_attribute_name(item), jsx_object_value(item)) else {
            continue;
        };

        collect_object_blocks(value, resolver, owner, &mut vec![name.to_owned()], out);
    }
}

fn object_member_name(
    item: &ObjectPropertyKind<'_>,
    resolver: Option<&Resolver<'_, '_>>,
) -> Option<String> {
    let ObjectPropertyKind::ObjectProperty(prop) = item else {
        return None;
    };

    if prop.computed || prop.method || prop.kind != PropertyKind::Init {
        return None;
    }

    property_key_to_string(&prop.key, false, resolver)
}

fn jsx_attribute_name<'a>(item: &'a JSXAttributeItem<'_>) -> Option<&'a str> {
    let JSXAttributeItem::Attribute(attr) = item else {
        return None;
    };
    let JSXAttributeName::Identifier(name) = &attr.name else {
        return None;
    };

    Some(name.name.as_str())
}

fn jsx_object_value<'a>(item: &'a JSXAttributeItem<'a>) -> Option<&'a ObjectExpression<'a>> {
    let JSXAttributeItem::Attribute(attr) = item else {
        return None;
    };
    let Some(JSXAttributeValue::ExpressionContainer(container)) = &attr.value else {
        return None;
    };

    match container.expression.as_expression()?.get_inner_expression() {
        Expression::ObjectExpression(obj) => Some(obj),
        _ => None,
    }
}
