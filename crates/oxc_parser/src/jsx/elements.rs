use oxc_allocator::{Allocator, ArenaBox, Dummy};
use oxc_ast::ast::*;
use oxc_span::{GetSpan, Span};
use oxc_syntax::line_terminator::is_line_terminator;

use super::JSXClosing;
use crate::{
    Context, ParserConfig as Config, ParserImpl, diagnostics,
    lexer::{Kind, RawTag},
};

/// The same opening tag can occur in script, a render block, or a child list.
pub(super) enum ParsedElement<'a> {
    Element(ArenaBox<'a, JSXElement<'a>>),
    Style(ArenaBox<'a, TSRXStyleElement<'a>>),
    Script(ArenaBox<'a, TSRXScriptElement<'a>>),
}

impl<'a> Dummy<'a> for ParsedElement<'a> {
    fn dummy(allocator: &'a Allocator) -> Self {
        Self::Element(Dummy::dummy(allocator))
    }
}

impl<'a> ParsedElement<'a> {
    pub(super) fn into_expression(self) -> Expression<'a> {
        match self {
            Self::Element(e) => Expression::JSXElement(e),
            Self::Style(e) => Expression::Style(e),
            Self::Script(e) => Expression::Script(e),
        }
    }

    pub(super) fn into_child(self) -> JSXChild<'a> {
        match self {
            Self::Element(e) => JSXChild::Element(e),
            Self::Style(e) => JSXChild::Style(e),
            Self::Script(e) => JSXChild::Script(e),
        }
    }
}

impl<'a, C: Config> ParserImpl<'a, C> {
    pub(super) fn at_jsx_element_name(&self) -> bool {
        self.cur_kind().is_identifier_name()
            || (self.at(Kind::LCurly) && self.source_type.is_tsrx())
    }

    pub(super) fn parse_tsrx_render_tag(&mut self, start: u32) -> JSXChild<'a> {
        if self.at(Kind::RAngle) {
            JSXChild::Fragment(self.parse_jsx_fragment(start, false))
        } else {
            self.parse_jsx_element(start, false).into_child()
        }
    }

    pub(super) fn parse_dynamic_name(&mut self) -> JSXElementName<'a> {
        let start = self.cur_start();
        self.bump_any();
        // Parentheses are significant in this grammar, including in computed keys.
        let preserve_parens = self.options.preserve_parens;
        self.options.preserve_parens = true;
        let expr = self.context_add(
            Context::In | Context::TSRXBracketed,
            Self::parse_assignment_expression_or_higher,
        );
        self.options.preserve_parens = preserve_parens;
        self.expect(Kind::RCurly);
        JSXElementName::new_dynamic(self.end_span(start), expr, self)
    }

    pub(super) fn tsrx_raw_tag(
        &self,
        name: &JSXElementName<'a>,
        self_closing: bool,
    ) -> Option<RawTag> {
        if !self.source_type.is_tsrx() {
            return None;
        }
        let JSXElementName::Identifier(id) = name else { return None };
        match id.name.as_str() {
            "script" if !self_closing => Some(RawTag::Script),
            "style" => {
                let rest = &self.source_text[self.cur_token().end() as usize..];
                let whitespace = |ch| matches!(ch, ' ' | '\t') || is_line_terminator(ch);
                (self_closing || !rest.trim_start_matches(whitespace).starts_with('{'))
                    .then_some(RawTag::Style)
            }
            _ => None,
        }
    }

    pub(super) fn parse_raw_element(
        &mut self,
        opening: ArenaBox<'a, JSXOpeningElement<'a>>,
        tag: RawTag,
        self_closing: bool,
        in_jsx_child: bool,
    ) -> ParsedElement<'a> {
        let (content, closing) = if self_closing {
            (None, None)
        } else {
            let mut span = Span::empty(opening.span.end);
            if self.at(Kind::JSXText) {
                span = self.cur_token().span();
                self.advance_for_jsx_child();
            }
            let start = self.cur_start();
            if !self.eat(Kind::LAngle) {
                return self
                    .fatal_error(diagnostics::tsrx_unclosed_raw_tag(opening.span, tag.name()));
            }
            self.expect(Kind::Slash);
            let JSXClosing::Element(closing) = self.parse_jsx_closing_inline(start, in_jsx_child)
            else {
                return self.unexpected();
            };
            (
                Some(TSRXRawText::boxed(span, span.source_text(self.source_text), self)),
                Some(closing),
            )
        };
        let span = self.end_span(opening.span.start);
        match tag {
            RawTag::Style => {
                ParsedElement::Style(TSRXStyleElement::boxed(span, opening, content, closing, self))
            }
            RawTag::Script => ParsedElement::Script(TSRXScriptElement::boxed(
                span, opening, content, closing, self,
            )),
        }
    }
}

/// Walk member chains iteratively. A computed key has its own, slightly wider grammar.
pub(super) fn invalid_dynamic_name(mut expr: &Expression<'_>) -> Option<Span> {
    if matches!(expr, Expression::StringLiteral(_)) {
        return None;
    }
    let mut keys = Vec::new();
    loop {
        if let Some(member) = expr.as_member_expression() {
            if let MemberExpression::ComputedMemberExpression(m) = member {
                keys.push(&m.expression);
            }
            expr = member.object();
            if !matches!(expr, Expression::ThisExpression(_)) {
                continue;
            }
        } else if !matches!(expr, Expression::Identifier(id) if id.name != "undefined") {
            return Some(expr.span());
        }
        loop {
            expr = keys.pop()?;
            if expr.is_member_expression() {
                break;
            }
            if !matches!(
                expr,
                Expression::Identifier(_)
                    | Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
            ) {
                return Some(expr.span());
            }
        }
    }
}
