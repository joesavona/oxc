//! TSRX productions share the enclosing parser's TS, JSX and binding contexts.

use oxc_allocator::{ArenaBox, ArenaVec};
use oxc_ast::ast::*;
use oxc_span::{GetSpan, Span};

use crate::{
    Context, ParserConfig as Config, ParserImpl, StatementContext, diagnostics,
    js::VariableDeclarationParent,
    lexer::{Kind, can_start_tag},
};

impl<'a, C: Config> ParserImpl<'a, C> {
    /// Restore only the bracket bit. The callback may commit a change to
    /// another flag, for example when top-level `for await` implies ESM.
    #[inline]
    pub(crate) fn with_tsrx_brackets<R>(
        &mut self,
        bracketed: bool,
        parse: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let was = self.ctx.contains(Context::TSRXBracketed);
        self.ctx.set(Context::TSRXBracketed, bracketed);
        let result = parse(self);
        self.ctx.set(Context::TSRXBracketed, was);
        result
    }

    pub(crate) fn at_tsrx_expression(&mut self) -> bool {
        self.at(Kind::At) && self.source_type.is_tsrx() && self.lexer.after_tsrx_expression_at()
    }

    pub(crate) fn at_tsrx_function_body(&self) -> bool {
        self.at(Kind::At) && self.source_type.is_tsrx() && self.lexer.remaining().starts_with('{')
    }

    pub(crate) fn at_tsrx_render_boundary(&self) -> bool {
        self.source_type.is_tsrx()
            && self.at(Kind::LAngle)
            && self.cur_token().is_on_new_line()
            && can_start_tag(self.lexer.remaining())
    }

    /// Every directive leaves its final brace current. Only the outermost
    /// caller knows whether the following bytes belong to JSX text or script.
    pub(crate) fn parse_tsrx_expression(&mut self, jsx: bool) -> TSRXExpression<'a> {
        let start = self.cur_start();
        self.bump_any();
        if self.cur_start() != start + 1 {
            return self.unexpected();
        }
        let expr = self.context(
            Context::In | Context::TSRXBracketed,
            Context::Decorator | Context::Return,
            |p| {
                let expr = match p.cur_kind() {
                    Kind::LCurly => {
                        let body = p.parse_tsrx_render_block();
                        TSRXExpression::new_code_block(p.through_current(start), body, p)
                    }
                    Kind::If => TSRXExpression::If(p.parse_tsrx_if(start, jsx)),
                    Kind::For => TSRXExpression::For(p.parse_tsrx_for(start, jsx)),
                    Kind::Switch => TSRXExpression::Switch(p.parse_tsrx_switch(start)),
                    Kind::Try => TSRXExpression::Try(p.parse_tsrx_try(start, jsx)),
                    _ => {
                        return p.fatal_error(diagnostics::tsrx_orphan_clause(
                            p.through_current(start),
                        ));
                    }
                };
                if jsx {
                    p.expect_jsx_child(Kind::RCurly);
                } else {
                    p.expect(Kind::RCurly);
                }
                expr
            },
        );
        // In unbracketed statement position, a following slash starts a
        // regex and a less-than starts the next statement. Mark the token
        // so even an enclosing binary expression leaves it for ASI.
        let statement_end = !jsx
            && match self.cur_kind() {
                // A tag-like `<` after any template value starts another tag.
                Kind::LAngle if can_start_tag(self.lexer.remaining()) => true,
                Kind::Slash
                | Kind::SlashEq
                | Kind::LAngle
                | Kind::LtEq
                | Kind::ShiftLeft
                | Kind::ShiftLeftEq => {
                    !matches!(&expr, TSRXExpression::CodeBlock(_))
                        && !self.ctx.contains(Context::TSRXBracketed)
                }
                _ => false,
            };
        if statement_end {
            self.token.mark_tsrx_statement_start();
        }
        expr
    }

    pub(crate) fn parse_tsrx_element_statement(&mut self, ctx: StatementContext) -> Statement<'a> {
        let start = self.cur_start();
        let saved = std::mem::replace(&mut self.state.tsrx_statement_tag, start);
        // Use the ordinary expression path to disambiguate generic arrows
        // and preserve binary, conditional, assertion and comma continuations.
        let element = self.parse_expr();
        self.state.tsrx_statement_tag = saved;
        if element.is_tsrx_tag() {
            let terminated = ctx.is_single_statement() && self.eat(Kind::Semicolon);
            Statement::new_tsrx_element_statement(self.end_span(start), element, terminated, self)
        } else {
            self.parse_expression_statement(start, element)
        }
    }

    pub(super) fn finish_tsrx_tag(&mut self, start: u32) {
        let bare = self.state.tsrx_statement_tag == start;
        if self.at(Kind::LAngle) {
            let newline = self.cur_token().is_on_new_line();
            if can_start_tag(self.lexer.remaining()) {
                if bare || newline {
                    self.token.mark_tsrx_statement_start();
                } else {
                    self.set_fatal_error(diagnostics::adjacent_jsx_elements(
                        self.cur_token().span(),
                    ));
                }
            } else if bare && newline {
                self.token.mark_tsrx_statement_start();
            }
        }
        if bare
            && (self.cur_kind().is_assignment_operator()
                || (matches!(self.cur_kind(), Kind::As | Kind::Satisfies)
                    && self.cur_token().is_on_new_line()))
        {
            self.token.mark_tsrx_statement_start();
        }
    }

    fn through_current(&self, start: u32) -> Span {
        Span::new(start, self.cur_token().end())
    }

    fn eat_tsrx_clause(&mut self, name: &str, jsx: bool) -> Option<u32> {
        if self.fatal_error.is_some() || !self.lexer.at_tsrx_clause(name, jsx) {
            return None;
        }
        self.bump_any(); // }
        let start = self.cur_start();
        if !self.eat(Kind::At) {
            self.set_fatal_error(diagnostics::tsrx_clause_prefix(self.cur_token().span()));
            return None;
        }
        self.bump_any(); // clause keyword
        Some(start)
    }

    pub(crate) fn parse_tsrx_function_body(&mut self) -> ArenaBox<'a, FunctionBody<'a>> {
        let start = self.cur_start();
        self.bump_any(); // @
        let depth = std::mem::replace(&mut self.state.cover_depth, 0);
        let mut directives = ArenaVec::new_in(self);
        let (setup, render) = self.context(
            Context::Return | Context::In,
            Context::TopLevel | Context::Decorator | Context::TSRXBracketed,
            |p| p.parse_tsrx_contents(Some(&mut directives)),
        );
        self.state.cover_depth = depth;
        self.expect(Kind::RCurly);
        let span = self.end_span(start);
        let mut statements = ArenaVec::with_capacity_in(1, self);
        statements.push(Statement::new_tsrx_function_body(span, directives, setup, render, self));
        FunctionBody::boxed(span, ArenaVec::new_in(self), statements, self)
    }

    fn parse_tsrx_if(&mut self, start: u32, jsx: bool) -> ArenaBox<'a, TSRXIfExpression<'a>> {
        self.bump_any(); // if
        let test = self.parse_paren_expression();
        let consequent = self.parse_tsrx_render_block();
        let alternate = self.eat_tsrx_clause("else", jsx).map(|start| {
            let body = if self.at(Kind::If) {
                TSRXIfAlternate::If(self.parse_tsrx_if(self.cur_start(), jsx))
            } else {
                TSRXIfAlternate::Block(self.parse_tsrx_render_block())
            };
            TSRXElseClause::boxed(self.through_current(start), body, self)
        });
        TSRXIfExpression::boxed(self.through_current(start), test, consequent, alternate, self)
    }

    fn parse_tsrx_try(&mut self, start: u32, jsx: bool) -> ArenaBox<'a, TSRXTryExpression<'a>> {
        self.bump_any();
        let block = self.parse_tsrx_render_block();
        let pending = self.eat_tsrx_clause("pending", jsx).map(|start| {
            let body = self.parse_tsrx_render_block();
            TSRXPendingClause::boxed(self.through_current(start), body, self)
        });
        let handler = self.eat_tsrx_clause("catch", jsx).map(|start| {
            let (mut param, mut reset) = (None, None);
            if self.eat(Kind::LParen) {
                param = Some(self.parse_tsrx_catch_binding());
                if self.eat(Kind::Comma) {
                    if !self.cur_kind().is_binding_identifier() {
                        self.set_unexpected();
                    }
                    reset = Some(self.parse_tsrx_catch_binding());
                }
                self.expect(Kind::RParen);
            }
            let brace = self.cur_start();
            let (setup, render) = self.parse_tsrx_contents(None);
            let body = TSRXCatchBody::boxed(self.through_current(brace), setup, render, self);
            TSRXCatchClause::boxed(self.through_current(start), param, reset, body, self)
        });
        if pending.is_none() && handler.is_none() && self.fatal_error.is_none() {
            self.error(diagnostics::tsrx_missing_handler(self.through_current(start)));
        }
        TSRXTryExpression::boxed(self.through_current(start), block, pending, handler, self)
    }

    fn parse_tsrx_catch_binding(&mut self) -> CatchParameter<'a> {
        let start = self.cur_start();
        let (pattern, ty) = self.parse_binding_pattern_with_type_annotation();
        CatchParameter::new(self.end_span(start), pattern, ty, self)
    }

    fn parse_tsrx_switch(&mut self, start: u32) -> ArenaBox<'a, TSRXSwitchExpression<'a>> {
        self.bump_any();
        let discriminant = self.parse_paren_expression();
        self.expect(Kind::LCurly);
        let mut default = None;
        let mut cases = ArenaVec::new_in(self);
        while self.more_tsrx_items() {
            let start = self.cur_start();
            self.expect(Kind::At);
            if self.cur_start() != start + 1 {
                return self.unexpected();
            }
            let test = if self.eat(Kind::Case) {
                Some(self.parse_expr())
            } else {
                let span = self.through_current(start);
                self.expect(Kind::Default);
                if let Some(first) = default {
                    self.error(diagnostics::switch_multiple_default_clause(first, span));
                } else {
                    default = Some(span);
                }
                None
            };
            self.expect(Kind::Colon);
            let brace = self.cur_token().span();
            self.expect(Kind::LCurly);
            let mut items = ArenaVec::new_in(self);
            while self.more_tsrx_items() {
                let start = self.cur_start();
                let output = if self.eat(Kind::LCurly) {
                    Some(JSXChild::ExpressionContainer(
                        self.parse_jsx_container(start, false, false),
                    ))
                } else {
                    self.parse_tsrx_output()
                };
                items.push(if let Some(child) = output {
                    TSRXSwitchItem::new_render(child.span(), child, self)
                } else {
                    let stmt = self.parse_tsrx_setup();
                    TSRXSwitchItem::new_setup(stmt.span(), stmt, self)
                });
            }
            self.expect_closing(Kind::RCurly, brace);
            let body = TSRXCaseBlock::boxed(self.end_span(brace.start), items, self);
            cases.push(TSRXSwitchCase::new(self.end_span(start), test, body, self));
        }
        TSRXSwitchExpression::boxed(self.through_current(start), discriminant, cases, self)
    }

    fn more_tsrx_items(&self) -> bool {
        self.fatal_error.is_none() && !matches!(self.cur_kind(), Kind::RCurly | Kind::Eof)
    }

    fn parse_tsrx_setup(&mut self) -> Statement<'a> {
        self.with_tsrx_brackets(false, |p| {
            p.parse_statement_list_item(StatementContext::StatementList)
        })
    }

    fn parse_tsrx_output(&mut self) -> Option<JSXChild<'a>> {
        let start = self.cur_start();
        if self.eat(Kind::LAngle) {
            Some(self.parse_tsrx_render_tag(start))
        } else if self.at_tsrx_expression() {
            Some(self.parse_tsrx_expression(false).into())
        } else {
            None
        }
    }

    fn parse_tsrx_render_block(&mut self) -> ArenaBox<'a, TSRXRenderBlock<'a>> {
        let start = self.cur_start();
        let (setup, render) = self.parse_tsrx_contents(None);
        TSRXRenderBlock::boxed(self.through_current(start), setup, render, self)
    }

    fn parse_tsrx_contents(
        &mut self,
        mut prologue: Option<&mut ArenaVec<'a, Directive<'a>>>,
    ) -> (ArenaVec<'a, Statement<'a>>, Option<JSXChild<'a>>) {
        let brace = self.cur_token().span();
        self.expect(Kind::LCurly);
        let mut setup = ArenaVec::new_in(self);
        let mut render = None;
        while self.more_tsrx_items() {
            if self.eat(Kind::Semicolon) {
                continue;
            }
            if render.is_some() {
                self.set_fatal_error(diagnostics::tsrx_after_output(self.cur_token().span()));
                break;
            }
            render = self.parse_tsrx_output();
            if render.is_none() {
                if setup.is_empty()
                    && self.at(Kind::Str)
                    && let Some(directives) = prologue.as_deref_mut()
                {
                    if let Some(stmt) =
                        self.with_tsrx_brackets(false, |p| p.parse_possible_directive(directives))
                    {
                        setup.push(stmt);
                    }
                } else {
                    setup.push(self.parse_tsrx_setup());
                }
            }
        }
        if self.at(Kind::Eof) && self.fatal_error.is_none() {
            self.set_fatal_error(diagnostics::expect_closing(
                Kind::RCurly,
                self.cur_kind(),
                self.cur_token().span(),
                brace,
            ));
        }
        (setup, render)
    }

    fn parse_tsrx_for(&mut self, start: u32, jsx: bool) -> ArenaBox<'a, TSRXForExpression<'a>> {
        self.bump_any(); // for
        let r#await = self.eat_for_await();
        let paren = self.cur_token().span();
        self.expect(Kind::LParen);

        let decl_start = self.cur_start();
        let kind = if self.eat(Kind::Let) {
            VariableDeclarationKind::Let
        } else if self.eat(Kind::Const) {
            VariableDeclarationKind::Const
        } else {
            return self.fatal_error(diagnostics::tsrx_for_header(self.cur_token().span()));
        };
        let binding = self.context_remove(Context::In, |p| {
            p.parse_variable_declaration(decl_start, kind, VariableDeclarationParent::For, false)
        });
        if binding.declarations.len() > 1 {
            self.error(diagnostics::multiple_declarations_in_for_loop_head(false, binding.span));
        }
        if binding.has_init() {
            self.error(diagnostics::tsrx_for_initializer(binding.span));
        }
        if !self.eat(Kind::Of) {
            return self.fatal_error(diagnostics::tsrx_for_header(self.cur_token().span()));
        }
        let iterable = self.parse_assignment_expression_or_higher();
        let mut index = None;
        let mut key = None;
        if self.eat(Kind::Semicolon) {
            if self.cur_src() == "index" {
                self.bump_any();
                index = Some(self.parse_binding_identifier());
                let _ = self.eat(Kind::Semicolon);
            }
            if self.cur_src() == "key" {
                self.bump_any();
                key = Some(self.parse_expr());
            }
        }
        self.expect_closing(Kind::RParen, paren);

        let body = self.parse_tsrx_render_block();
        let iteration = TSRXForIteration::boxed(
            Span::new(start, body.span.end),
            r#await,
            iterable,
            binding,
            index,
            key,
            body,
            self,
        );
        let empty = self.eat_tsrx_clause("empty", jsx).map(|start| {
            let body = self.parse_tsrx_render_block();
            TSRXEmptyClause::boxed(self.through_current(start), body, self)
        });
        TSRXForExpression::boxed(self.through_current(start), iteration, empty, self)
    }
}
