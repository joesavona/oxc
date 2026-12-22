use crate::{Codegen, Context, Gen, GenExpr};
use oxc_ast::ast::*;
use oxc_span::{GetSpan, Span};
use oxc_syntax::precedence::Precedence;

impl Gen for TSRXExpression<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        match self {
            Self::CodeBlock(n) => n.print(p, ctx),
            Self::If(n) => n.print(p, ctx),
            Self::Try(n) => n.print(p, ctx),
            Self::For(n) => n.print(p, ctx),
            Self::Switch(n) => n.print(p, ctx),
            Self::Style(n) => n.print(p, ctx),
            Self::Script(n) => n.print(p, ctx),
        }
    }
}

impl Gen for TSRXCodeBlock<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        p.add_source_mapping(self.span);
        p.print_ascii_byte(b'@');
        self.body.print(p, ctx);
    }
}

impl Gen for TSRXFunctionBody<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        p.add_source_mapping(self.span);
        p.print_ascii_byte(b'@');
        let brace = Span::new((self.span.start + 1).min(self.span.end), self.span.end);
        print_render_block(
            p,
            ctx,
            brace,
            Some(&self.directives),
            &self.setup,
            self.render.as_ref(),
        );
    }
}

fn print_condition(p: &mut Codegen, test: &Expression<'_>) {
    p.print_soft_space();
    p.print_ascii_byte(b'(');
    p.print_expression(test);
    p.print_ascii_byte(b')');
    p.print_soft_space();
}

fn print_clause(p: &mut Codegen, span: Span, keyword: &str) {
    p.print_soft_space();
    p.print_orphan_comments_before(span.start);
    p.add_source_mapping(span);
    p.print_str(keyword);
}

impl Gen for TSRXIfExpression<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        let mut branch = self;
        p.add_source_mapping(self.span);
        p.print_str("@if");
        loop {
            print_condition(p, &branch.test);
            branch.consequent.print(p, ctx);
            let Some(clause) = &branch.alternate else { break };
            print_clause(p, clause.span, "@else");
            match &clause.body {
                TSRXIfAlternate::Block(block) => {
                    p.print_soft_space();
                    block.print(p, ctx);
                    break;
                }
                TSRXIfAlternate::If(next) => {
                    p.print_ascii_byte(b' ');
                    p.add_source_mapping(next.span);
                    p.print_str("if");
                    branch = next;
                }
            }
        }
    }
}

impl Gen for CatchParameter<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        self.pattern.print(p, ctx);
        if let Some(ty) = &self.type_annotation {
            p.print_colon();
            p.print_soft_space();
            ty.print(p, ctx);
        }
    }
}

impl Gen for TSRXTryExpression<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        p.add_source_mapping(self.span);
        p.print_str("@try");
        p.print_soft_space();
        self.block.print(p, ctx);
        if let Some(pending) = &self.pending {
            print_clause(p, pending.span, "@pending");
            p.print_soft_space();
            pending.body.print(p, ctx);
        }
        if let Some(handler) = &self.handler {
            print_clause(p, handler.span, "@catch");
            if let Some(param) = &handler.param {
                p.print_soft_space();
                p.print_ascii_byte(b'(');
                param.print(p, ctx);
                if let Some(reset) = &handler.reset_param {
                    p.print_comma();
                    p.print_soft_space();
                    reset.print(p, ctx);
                }
                p.print_ascii_byte(b')');
            }
            p.print_soft_space();
            let b = &handler.body;
            print_render_block(p, ctx, b.span, None, &b.setup, b.render.as_ref());
        }
    }
}

impl Gen for TSRXSwitchExpression<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        p.add_source_mapping(self.span);
        p.print_str("@switch");
        print_condition(p, &self.discriminant);
        let single_line = self.cases.is_empty() && !p.has_orphan_comments_before(self.span.end);
        p.print_curly_braces(self.span, single_line, |p| {
            for case in &self.cases {
                p.print_orphan_comments_before(case.span.start);
                p.print_indent();
                p.add_source_mapping(case.span);
                if let Some(test) = &case.test {
                    p.print_str("@case ");
                    p.print_expression(test);
                } else {
                    p.print_str("@default");
                }
                p.print_colon();
                p.print_soft_space();
                case.body.print(p, ctx);
                p.print_soft_newline();
            }
            p.print_orphan_comments_before(self.span.end);
        });
        p.needs_semicolon = false;
    }
}

impl Gen for TSRXCaseBlock<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        let single_line = self.items.is_empty() && !p.has_orphan_comments_before(self.span.end);
        p.print_curly_braces(self.span, single_line, |p| {
            for item in &self.items {
                p.print_orphan_comments_before(item.span().start);
                p.print_semicolon_if_needed();
                match item {
                    TSRXSwitchItem::Setup(n) => n.statement.print(p, ctx),
                    TSRXSwitchItem::Render(n) => {
                        p.print_indent();
                        n.child.print(p, ctx);
                        p.print_soft_newline();
                    }
                }
            }
            p.print_orphan_comments_before(self.span.end);
        });
        p.needs_semicolon = false;
    }
}

impl Gen for TSRXForExpression<'_> {
    fn r#gen(&self, p: &mut Codegen, _ctx: Context) {
        let it = &self.iteration;
        let ctx = Context::empty();
        p.add_source_mapping(self.span);
        p.print_str("@for");
        if it.r#await {
            p.print_str(" await");
        }
        p.print_soft_space();
        p.print_ascii_byte(b'(');
        it.binding.print(p, ctx);
        p.print_str(" of ");
        it.iterable.print_expr(p, Precedence::Comma, ctx);
        if let Some(index) = &it.index {
            p.print_semicolon();
            p.print_soft_space();
            p.print_str("index ");
            index.print(p, ctx);
        }
        if let Some(key) = &it.key {
            p.print_semicolon();
            p.print_soft_space();
            p.print_str("key ");
            p.print_expression(key);
        }
        p.print_ascii_byte(b')');
        p.print_soft_space();
        it.body.print(p, ctx);
        if let Some(empty) = &self.empty {
            print_clause(p, empty.span, "@empty");
            p.print_soft_space();
            empty.body.print(p, ctx);
        }
    }
}

impl Gen for TSRXRenderBlock<'_> {
    fn r#gen(&self, p: &mut Codegen, ctx: Context) {
        print_render_block(p, ctx, self.span, None, &self.setup, self.render.as_ref());
    }
}

fn print_render_block(
    p: &mut Codegen,
    ctx: Context,
    span: Span,
    prologue: Option<&[Directive<'_>]>,
    setup: &[Statement<'_>],
    render: Option<&JSXChild<'_>>,
) {
    let single_line = prologue.is_none_or(<[_]>::is_empty)
        && setup.is_empty()
        && render.is_none()
        && !p.has_orphan_comments_before(span.end);
    p.print_curly_braces(span, single_line, |p| {
        let end = render.map_or(span.end, |r| r.span().start);
        if let Some(directives) = prologue {
            p.print_directives_and_statements(directives, setup, end, ctx);
        } else {
            p.print_stmts_with_orphan_flush(setup, end, ctx);
        }
        if let Some(render) = render {
            p.print_semicolon_if_needed();
            p.print_indent();
            render.print(p, ctx);
            p.print_soft_newline();
            p.print_orphan_comments_before(span.end);
        }
    });
    p.needs_semicolon = false;
}

impl Gen for TSRXElementStatement<'_> {
    fn r#gen(&self, p: &mut Codegen, _ctx: Context) {
        p.print_comments_at(self.span.start);
        p.print_indent();
        p.print_expression(&self.element);
        if self.terminated {
            p.print_semicolon();
        }
        p.print_soft_newline();
        p.after_bare_element = !self.terminated;
    }
}
