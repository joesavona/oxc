//! [JSX](https://facebook.github.io/jsx)

use std::fmt::{self, Display};

use oxc_str::Str;

use crate::ast::*;

// 1.2 JSX Elements

impl Display for JSXIdentifier<'_> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.fmt(f)
    }
}

impl Display for JSXNamespacedName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace.name, self.name.name)
    }
}

impl<'a> JSXElementName<'a> {
    /// Get this [`JSXElementName`]'s root identifier reference.
    ///
    /// e.g. `Foo` in `<Foo>` or `<Foo.bar>` or `<Foo.bar.qux>`.
    ///
    /// Returns [`None`] for any of:
    /// * `<div>`
    /// * `<this>`
    /// * `<this.bar>`
    /// * `<Foo:Bar>` - [namespaced identifiers](JSXElementName::NamespacedName)
    pub fn get_identifier(&self) -> Option<&IdentifierReference<'a>> {
        match self {
            JSXElementName::Identifier(_)
            | JSXElementName::NamespacedName(_)
            | JSXElementName::Dynamic(_)
            | JSXElementName::ThisExpression(_) => None,
            JSXElementName::IdentifierReference(ident) => Some(ident),
            JSXElementName::MemberExpression(member_expr) => member_expr.get_identifier(),
        }
    }

    /// Get this [`JSXElementName`]'s identifier as a [`Str`], if it is a plain identifier
    /// or identifier reference.
    ///
    /// e.g. `Foo` in `<Foo>`, or `div` in `<div>`.
    ///
    /// Returns [`None`] for any of:
    /// * `<this>`
    /// * `<Foo.bar>`
    /// * `<Foo:Bar>` - [namespaced identifiers](JSXElementName::NamespacedName)
    pub fn get_identifier_name(&self) -> Option<Str<'a>> {
        match self {
            Self::Identifier(id) => Some(id.as_ref().name),
            Self::IdentifierReference(id) => Some(id.as_ref().name.into()),
            _ => None,
        }
    }
}

impl<'a> JSXMemberExpression<'a> {
    /// Get the identifier being referenced, if there is one.
    ///
    /// e.g. `Foo` in `<Foo.bar>` or `<Foo.bar.qux>`.
    ///
    /// Returns [`None`] if the root of the [`JSXMemberExpression`] is `this`
    /// e.g. `<this.bar>` or `<this.bar.qux>`.
    pub fn get_identifier(&self) -> Option<&IdentifierReference<'a>> {
        self.object.get_identifier()
    }
}

impl<'a> JSXMemberExpressionObject<'a> {
    /// Get the identifier being referenced, if there is one.
    ///
    /// e.g. `Foo` in `<Foo.bar>` or `<Foo.bar.qux>`.
    ///
    /// Returns [`None`] if the root of the [`JSXMemberExpressionObject`] is `this`
    /// e.g. `<this.bar>` or `<this.bar.qux>`.
    pub fn get_identifier(&self) -> Option<&IdentifierReference<'a>> {
        let mut object = self;
        loop {
            match object {
                JSXMemberExpressionObject::IdentifierReference(ident) => return Some(ident),
                JSXMemberExpressionObject::MemberExpression(member_expr) => {
                    object = &member_expr.object;
                }
                JSXMemberExpressionObject::ThisExpression(_) => return None,
            }
        }
    }
}

impl Display for JSXMemberExpression<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.object, self.property)
    }
}

impl Display for JSXMemberExpressionObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentifierReference(id) => id.fmt(f),
            Self::MemberExpression(expr) => expr.fmt(f),
            Self::ThisExpression(_) => "this".fmt(f),
        }
    }
}

impl Display for JSXElementName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Identifier(ident) => ident.fmt(f),
            Self::IdentifierReference(ident) => ident.fmt(f),
            Self::Dynamic(name) => match &name.expression {
                Expression::Identifier(id) => write!(f, "{{{id}}}"),
                _ => f.write_str("{…}"),
            },
            Self::NamespacedName(namespaced) => namespaced.fmt(f),
            Self::MemberExpression(member_expr) => member_expr.fmt(f),
            Self::ThisExpression(_) => "this".fmt(f),
        }
    }
}

impl JSXExpression<'_> {
    /// Determines whether the given expr is a `undefined` literal.
    pub fn is_undefined(&self) -> bool {
        matches!(self, Self::Identifier(ident) if ident.name == "undefined")
    }
}

impl JSXAttribute<'_> {
    /// Returns `true` if this attribute's name is the expected `name`.
    ///
    /// Use [`JSXAttribute::is_identifier_ignore_case`] if you want to ignore
    /// upper/lower case differences.
    pub fn is_identifier(&self, name: &str) -> bool {
        matches!(&self.name, JSXAttributeName::Identifier(ident) if ident.name == name)
    }

    /// Returns `true` if this attribute's name is the expected `name`, ignoring casing.
    pub fn is_identifier_ignore_case(&self, name: &str) -> bool {
        matches!(&self.name, JSXAttributeName::Identifier(ident) if ident.name.eq_ignore_ascii_case(name))
    }

    /// Returns `true` if this is a React `key`.
    ///
    /// ## Example
    /// ```tsx
    /// <Foo key="value" /> // -> `true`
    /// <Foo bar="value" /> // -> `false`
    /// ```
    pub fn is_key(&self) -> bool {
        self.is_identifier("key")
    }
}

impl<'a> JSXAttributeName<'a> {
    /// Try to convert this attribute name into an [`JSXIdentifier`].
    ///
    /// Returns [`None`] for [namespaced names](JSXAttributeName::NamespacedName).
    pub fn as_identifier(&self) -> Option<&JSXIdentifier<'a>> {
        match self {
            Self::Identifier(ident) => Some(ident.as_ref()),
            Self::NamespacedName(_) => None,
        }
    }

    /// Get the rightmost identifier in the attribute name.
    ///
    /// ## Example
    /// ```tsx
    /// <Foo bar={123} /> // -> `bar`
    /// <Foo bar:qux={123} /> // -> `qux`
    /// ```
    pub fn get_identifier(&self) -> &JSXIdentifier<'a> {
        match self {
            Self::Identifier(ident) => ident.as_ref(),
            Self::NamespacedName(namespaced) => &namespaced.name,
        }
    }
}
impl<'a> JSXAttributeValue<'a> {
    /// Get the contained [`StringLiteral`], or [`None`] if this is some other kind of value.
    pub fn as_string_literal(&self) -> Option<&StringLiteral<'a>> {
        match self {
            Self::StringLiteral(lit) => Some(lit.as_ref()),
            _ => None,
        }
    }
}

impl<'a> JSXAttributeItem<'a> {
    /// Get the contained [`JSXAttribute`] if it is an attribute item, otherwise returns [`None`].
    ///
    /// This is the inverse of [`JSXAttributeItem::as_spread`].
    pub fn as_attribute(&self) -> Option<&JSXAttribute<'a>> {
        match self {
            Self::Attribute(attr) => Some(attr),
            Self::ShorthandAttribute(_) | Self::SpreadAttribute(_) => None,
        }
    }

    /// Get the contained [`JSXSpreadAttribute`] if it is a spread attribute item,
    /// otherwise returns [`None`].
    ///
    /// This is the inverse of [`JSXAttributeItem::as_attribute`].
    pub fn as_spread(&self) -> Option<&JSXSpreadAttribute<'a>> {
        match self {
            Self::ShorthandAttribute(_) | Self::Attribute(_) => None,
            Self::SpreadAttribute(spread) => Some(spread),
        }
    }
}

impl JSXChild<'_> {
    /// Returns `true` if this an [expression container](JSXChild::ExpressionContainer).
    pub const fn is_expression_container(&self) -> bool {
        matches!(self, Self::ExpressionContainer(_))
    }
}

impl<'a> TSRXForExpression<'a> {
    /// Direct render outputs in source order, including the empty fallback.
    pub fn render_outputs(&self) -> impl Iterator<Item = &JSXChild<'a>> {
        self.iteration
            .body
            .render
            .iter()
            .chain(self.empty.iter().filter_map(|b| b.body.render.as_ref()))
    }
}

impl<'a> FunctionBody<'a> {
    /// The authored `@{ ... }` shorthand, which shares the function scope.
    pub fn as_tsrx_function_body(&self) -> Option<&TSRXFunctionBody<'a>> {
        match self.statements.as_slice() {
            [Statement::TSRXFunctionBody(body)] if self.directives.is_empty() => Some(body),
            _ => None,
        }
    }
}

impl<'a> TSRXExpression<'a> {
    /// Tests direct render outputs in source order, including fallback and error branches.
    /// JSX evaluated only in setup, a key, or a branch condition is excluded.
    pub fn any_render_output(&self, mut test: impl FnMut(&JSXChild<'a>) -> bool) -> bool {
        match self {
            Self::CodeBlock(node) => node.body.render.as_ref().is_some_and(test),
            Self::For(node) => node.render_outputs().any(test),
            Self::If(node) => {
                let mut branch = node.as_ref();
                loop {
                    if branch.consequent.render.as_ref().is_some_and(&mut test) {
                        return true;
                    }
                    match branch.alternate.as_ref().map(|alternate| &alternate.body) {
                        None => return false,
                        Some(TSRXIfAlternate::Block(block)) => {
                            return block.render.as_ref().is_some_and(test);
                        }
                        Some(TSRXIfAlternate::If(next)) => branch = next,
                    }
                }
            }
            Self::Switch(node) => {
                node.cases.iter().flat_map(|case| &case.body.items).any(
                    |item| matches!(item, TSRXSwitchItem::Render(output) if test(&output.child)),
                )
            }
            Self::Try(node) => [
                node.block.render.as_ref(),
                node.pending.as_ref().and_then(|p| p.body.render.as_ref()),
                node.handler.as_ref().and_then(|h| h.body.render.as_ref()),
            ]
            .into_iter()
            .flatten()
            .any(test),
            Self::Style(_) | Self::Script(_) => false,
        }
    }
}

impl Expression<'_> {
    /// A tag that can also occur as a bare TSRX element statement.
    pub fn is_tsrx_tag(&self) -> bool {
        matches!(
            self,
            Self::JSXElement(_) | Self::JSXFragment(_) | Self::Style(_) | Self::Script(_)
        )
    }
}
