//! TSRX syntax within element names, attributes and template children.

use std::cell::Cell;

use oxc_allocator::{Box, CloneIn, Dummy, ReplaceWith, TakeIn, UnstableAddress};
use oxc_ast_macros::ast;
use oxc_estree::ESTree;
use oxc_span::{ContentEq, GetSpan, GetSpanMut, Span};
use oxc_str::Str;
use oxc_syntax::{GetNodeId, node::NodeId};

use super::{js::*, jsx::*};

/// A braced expression denoting the tag, as in `<{registry[name]} />`.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXDynamicName<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub expression: Expression<'a>,
}

/// The reference inside a shorthand attribute, as in `<input {value} />`.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXShorthandAttribute<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    /// The property name stays unchanged when its reference is renamed.
    pub name: Str<'a>,
    pub argument: IdentifierReference<'a>,
}

/// A verbatim style or script body, without entity or newline normalization.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXRawText<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub value: Str<'a>,
}

/// A line or block comment in template text. The value includes its delimiters.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXTemplateComment<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    pub value: Str<'a>,
}

/// A raw `<style>` element. A self-closing tag has no content or closing element.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXStyleElement<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    #[estree(via = JSXElementOpeningElement)]
    pub opening_element: Box<'a, JSXOpeningElement<'a>>,
    pub content: Option<Box<'a, TSRXRawText<'a>>>,
    pub closing_element: Option<Box<'a, JSXClosingElement<'a>>>,
}

/// A paired `<script>` with a verbatim body. The self-closing form is an ordinary JSX element.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXScriptElement<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    #[estree(via = JSXElementOpeningElement)]
    pub opening_element: Box<'a, JSXOpeningElement<'a>>,
    pub content: Option<Box<'a, TSRXRawText<'a>>>,
    pub closing_element: Option<Box<'a, JSXClosingElement<'a>>>,
}
