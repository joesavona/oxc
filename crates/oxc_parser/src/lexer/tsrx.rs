//! Directive lookahead cannot tokenize as JS until it knows whether a slash
//! begins a comment or is JSX text. In `<p>@for// sale</p>` it is text.

use std::{cmp::Reverse, iter::Peekable};

use oxc_allocator::{Allocator, ArenaVec};
use oxc_syntax::{
    identifier::{is_identifier_part, is_white_space},
    line_terminator::is_line_terminator,
};

use super::{Config, Lexer};

fn trim_space(text: &str) -> &str {
    text.trim_start_matches(|c| is_white_space(c) || is_line_terminator(c))
}

impl<'a, C: Config> Lexer<'a, C> {
    pub(super) fn at_tsrx_directive(&mut self) -> bool {
        self.tsrx_head(&self.remaining()[1..]).is_some()
    }

    pub(crate) fn after_tsrx_expression_at(&mut self) -> bool {
        matches!(self.tsrx_head(self.remaining()), Some("{" | "if" | "for" | "try" | "switch"))
    }

    fn tsrx_head(&mut self, rest: &'a str) -> Option<&'a str> {
        if rest.starts_with('{') {
            return Some("{");
        }
        let end = rest.find(|ch| !is_identifier_part(ch)).unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        let valid = match word {
            "for" => {
                let tail = self.after_trivia(tail);
                tail.starts_with('(')
                    || tail
                        .strip_prefix("await")
                        .is_some_and(|s| self.after_trivia(s).starts_with('('))
            }
            "if" | "switch" => self.after_trivia(tail).starts_with('('),
            "try" | "empty" | "pending" => self.after_trivia(tail).starts_with('{'),
            "catch" => self.after_trivia(tail).starts_with(['(', '{']),
            "else" => {
                let tail = self.after_trivia(tail);
                tail.starts_with('{')
                    || tail
                        .strip_prefix("if")
                        .is_some_and(|s| self.after_trivia(s).starts_with('('))
            }
            _ => false,
        };
        valid.then_some(word)
    }

    /// Called with the closing brace still current. Do not consume trivia
    /// unless it belongs to a clause. Even spaces can be significant JSX text.
    pub(crate) fn at_tsrx_clause(&mut self, name: &str, jsx: bool) -> bool {
        let rest = self.after_trivia(self.remaining());
        // An explicit @clause continues across JS trivia. A bare word
        // after a *template comment* is text, e.g. `/* note */ else {x}`.
        let head = match rest.strip_prefix('@') {
            Some(head) => head,
            None if jsx => trim_space(self.remaining()),
            None => rest,
        };
        head.starts_with(name) && self.tsrx_head(head) == Some(name)
    }

    fn after_trivia(&mut self, tail: &'a str) -> &'a str {
        let tail = trim_space(tail);
        if !tail.starts_with("//") && !tail.starts_with("/*") {
            return tail;
        }
        let source = self.source.whole();
        let index = self.tsrx_comments.get_or_insert_with(|| {
            self.allocator.alloc(CommentContinuations::new(source, self.allocator))
        });
        &source[index.skip(source.len() - tail.len())..]
    }
}

/// Built only if lookahead encounters possible comments. For each potential
/// opener (even in text), store the first nontrivia offset after it. Working
/// backwards lets candidates share the same terminator and lets adjacent
/// comments reuse the already computed continuation. Thus a line of repeated
/// `@for//` candidates never requires rescanning the suffix for each one.
pub(super) struct CommentContinuations<'a>(ArenaVec<'a, (u32, u32)>);

impl<'a> CommentContinuations<'a> {
    fn skip(&self, start: usize) -> usize {
        self.0
            .binary_search_by_key(&Reverse(start), |&(offset, _)| Reverse(offset as usize))
            .map_or(start, |i| self.0[i].1 as usize)
    }

    fn new(source: &str, allocator: &'a Allocator) -> Self {
        let mut index = Self(ArenaVec::new_in(&allocator));
        let mut lines = source.rmatch_indices(is_line_terminator).peekable();
        let mut blocks = source.rmatch_indices("*/").peekable();
        let mut line_tail = source.len();
        let mut block_tail = source.len();
        for (i, _) in source.rmatch_indices('/') {
            let tail = match source.as_bytes().get(i + 1) {
                Some(b'/') => index.continuation(source, i, &mut lines, &mut line_tail),
                Some(b'*') => index.continuation(source, i, &mut blocks, &mut block_tail),
                _ => continue,
            };
            #[expect(clippy::cast_possible_truncation, reason = "ValidSource fits in u32")]
            index.0.push((i as u32, tail as u32));
        }
        index
    }

    fn continuation<'s>(
        &self,
        source: &str,
        opener: usize,
        ends: &mut Peekable<impl Iterator<Item = (usize, &'s str)>>,
        cached_tail: &mut usize,
    ) -> usize {
        let mut after = None;
        // Neither byte of the opener can participate in its terminator.
        while let Some((pos, text)) = ends.next_if(|&(pos, _)| pos >= opener + 2) {
            after = Some(pos + text.len());
        }
        if let Some(end) = after {
            let next = source.len() - trim_space(&source[end..]).len();
            *cached_tail = self.skip(next);
        }
        *cached_tail
    }
}
