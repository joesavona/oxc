//! Lexical submodules and imports whose source resolves to a binding.

use std::cell::Cell;

use oxc_allocator::{Box, CloneIn, Dummy, GetAddress, ReplaceWith, TakeIn, UnstableAddress, Vec};
use oxc_ast_macros::ast;
use oxc_estree::ESTree;
use oxc_span::{ContentEq, GetSpan, GetSpanMut, Span};
use oxc_syntax::{GetNodeId, node::NodeId, scope::ScopeId};

use super::*;

/// A lexical module. Its name binds in the enclosing scope.
#[ast(visit)]
#[scope(flags = ScopeFlags::TsModuleBlock | ScopeFlags::StrictMode)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXModuleDeclaration<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    /// A binding or a quoted module name.
    pub id: TSRXModuleName<'a>,
    /// Only a quoted module may omit the body.
    #[scope(enter_before)]
    pub body: Option<TSRXModuleBody<'a>>,
    pub scope_id: Cell<Option<ScopeId>>,
}

/// The name written after the module keyword.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut)]
pub enum TSRXModuleName<'a> {
    BindingIdentifier(BindingIdentifier<'a>) = 0,
    StringLiteral(StringLiteral<'a>) = 1,
}

/// A dotted declaration retains a separate binding and scope for each segment.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetAddress, GetNodeId, GetSpan, GetSpanMut)]
pub enum TSRXModuleBody<'a> {
    TSModuleBlock(Box<'a, TSModuleBlock<'a>>) = 0,
    TSRXModuleDeclaration(Box<'a, TSRXModuleDeclaration<'a>>) = 1,
}

/// An import with a lexical reference in source position.
#[ast(visit)]
#[derive(Debug)]
#[generate_derive(CloneIn, Dummy, ReplaceWith, TakeIn)]
#[generate_derive(ContentEq, ESTree, GetNodeId, GetSpan, GetSpanMut, UnstableAddress)]
pub struct TSRXImportDeclaration<'a> {
    pub node_id: Cell<NodeId>,
    pub span: Span,
    /// An empty vector represents an explicitly empty named import.
    pub specifiers: Vec<'a, ImportDeclarationSpecifier<'a>>,
    /// Resolves to the submodule in the enclosing lexical environment.
    pub source: IdentifierReference<'a>,
    /// The optional import attributes as authored.
    #[estree(rename = "attributes", via = TSRXImportDeclarationWithClause)]
    pub with_clause: Option<Box<'a, WithClause<'a>>>,
    /// Distinguishes type-only imports.
    pub import_kind: ImportOrExportKind,
}
