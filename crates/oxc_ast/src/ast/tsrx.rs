//! TypeScript Render Extensions.

use std::cell::Cell;

use oxc_allocator::{Box, CloneIn, Dummy, GetAddress, ReplaceWith, TakeIn, UnstableAddress, Vec};
use oxc_ast_macros::ast;
use oxc_estree::ESTree;
use oxc_span::{ContentEq, GetSpan, GetSpanMut, Span};
use oxc_syntax::{GetNodeId, node::NodeId, scope::ScopeId};

use super::*;

/// A TSRX template loop, including its optional fallback.
/// Only the iteration introduces the item and index bindings.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXForExpression<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub iteration: Box<'a, TSRXForIteration<'a>>,
    pub empty: Option<Box<'a, TSRXEmptyClause<'a>>>,
}

/// The part of a template loop from `@` through the end of its first block.
/// Evaluate the iterable in the enclosing scope. The key and body can see both bindings.
#[ast(visit)]
#[scope]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXForIteration<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub r#await: bool,
    pub iterable: Expression<'a>,
    #[scope(enter_before)]
    pub binding: Box<'a, VariableDeclaration<'a>>,
    pub index: Option<BindingIdentifier<'a>>,
    pub key: Option<Expression<'a>>,
    pub body: Box<'a, TSRXRenderBlock<'a>>,
    pub scope_id: Cell<Option<ScopeId>>,
}

/// A TSRX block contains setup statements followed by at most one render output.
#[ast(visit)]
#[scope]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXRenderBlock<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub setup: Vec<'a, Statement<'a>>,
    pub render: Option<JSXChild<'a>>,
    pub scope_id: Cell<Option<ScopeId>>,
}

/// Authored render syntax shared by expression and JSX child positions.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetAddress, GetNodeId, GetSpan, GetSpanMut)]
pub enum TSRXExpression<'a> {
    CodeBlock(Box<'a, TSRXCodeBlock<'a>>) = 41,
    If(Box<'a, TSRXIfExpression<'a>>) = 42,
    For(Box<'a, TSRXForExpression<'a>>) = 43,
    Switch(Box<'a, TSRXSwitchExpression<'a>>) = 44,
    Try(Box<'a, TSRXTryExpression<'a>>) = 45,
    Style(Box<'a, TSRXStyleElement<'a>>) = 46,
    Script(Box<'a, TSRXScriptElement<'a>>) = 47,
}

/// An explicit `@{ ... }` expression. Its block owns a lexical scope.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXCodeBlock<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub body: Box<'a, TSRXRenderBlock<'a>>,
}

/// The sole entry in a function body written as `@{ ... }`. Its setup shares the function scope.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXFunctionBody<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub directives: Vec<'a, Directive<'a>>,
    pub setup: Vec<'a, Statement<'a>>,
    pub render: Option<JSXChild<'a>>,
}

/// The span starts at `@empty`, outside the iteration scope.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXEmptyClause<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub body: Box<'a, TSRXRenderBlock<'a>>,
}

/// An authored template conditional, including any chained branches.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXIfExpression<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub test: Expression<'a>,
    pub consequent: Box<'a, TSRXRenderBlock<'a>>,
    pub alternate: Option<Box<'a, TSRXElseClause<'a>>>,
}

/// An `@else` keyword and the branch it introduces.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXElseClause<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub body: TSRXIfAlternate<'a>,
}

/// A terminal block or an `if` chain with no intervening block scope.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetAddress, GetNodeId, GetSpan, GetSpanMut)]
pub enum TSRXIfAlternate<'a> {
    Block(Box<'a, TSRXRenderBlock<'a>>) = 0,
    If(Box<'a, TSRXIfExpression<'a>>) = 1,
}

/// A render selection. The discriminant is outside the switch scope.
#[ast(visit)]
#[scope]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXSwitchExpression<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub discriminant: Expression<'a>,
    #[scope(enter_before)]
    pub cases: Vec<'a, TSRXSwitchCase<'a>>,
    pub scope_id: Cell<Option<ScopeId>>,
}

/// A default arm has no test. The case test is outside its body scope.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXSwitchCase<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub test: Option<Expression<'a>>,
    pub body: Box<'a, TSRXCaseBlock<'a>>,
}

/// A braced switch arm preserves its ordered mix of statements and rendered children.
#[ast(visit)]
#[scope]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXCaseBlock<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub items: Vec<'a, TSRXSwitchItem<'a>>,
    pub scope_id: Cell<Option<ScopeId>>,
}

/// A switch arm can interleave setup and output.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetAddress, GetNodeId, GetSpan, GetSpanMut)]
pub enum TSRXSwitchItem<'a> {
    Setup(Box<'a, TSRXCaseSetup<'a>>) = 0,
    Render(Box<'a, TSRXCaseRender<'a>>) = 1,
}

/// A template error or suspension boundary. Each branch owns its setup.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXTryExpression<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub block: Box<'a, TSRXRenderBlock<'a>>,
    pub pending: Option<Box<'a, TSRXPendingClause<'a>>>,
    pub handler: Option<Box<'a, TSRXCatchClause<'a>>>,
}

/// The fallback for a suspended template.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXPendingClause<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub body: Box<'a, TSRXRenderBlock<'a>>,
}

/// An error branch with optional error and reset bindings.
#[ast(visit)]
#[scope(flags = ScopeFlags::CatchClause)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXCatchClause<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub param: Option<CatchParameter<'a>>,
    pub reset_param: Option<CatchParameter<'a>>,
    pub body: Box<'a, TSRXCatchBody<'a>>,
    pub scope_id: Cell<Option<ScopeId>>,
}

#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXCaseSetup<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub statement: Statement<'a>,
}

#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXCaseRender<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub child: JSXChild<'a>,
}

#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXCatchBody<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub setup: Vec<'a, Statement<'a>>,
    pub render: Option<JSXChild<'a>>,
}

/// A bare element or fragment in statement position. For example,
/// `<a/>(x)` is two statements, while `(<a/>)(x)` is a call.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXElementStatement<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    /// An element, fragment, raw style or raw script.
    pub element: Expression<'a>,
    /// In single-statement position the element may consume a semicolon.
    /// In a statement list that semicolon is a separate EmptyStatement.
    pub terminated: bool,
}
