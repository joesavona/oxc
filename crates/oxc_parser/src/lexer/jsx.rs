use memchr::memchr;

use oxc_data_structures::branch_hints::cold_path;
use oxc_span::Span;
use oxc_syntax::{
    identifier::{is_identifier_part, is_identifier_start},
    line_terminator::is_line_terminator,
};

use crate::{config::LexerConfig as Config, diagnostics};

use super::{
    Kind, Lexer, Token, cold_branch,
    search::{SafeByteMatchTable, byte_search, safe_byte_match_table},
};

static NOT_ASCII_JSX_ID_CONTINUE_TABLE: SafeByteMatchTable =
    safe_byte_match_table!(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'-')));

static JSX_CHILD_END_TABLE: SafeByteMatchTable =
    safe_byte_match_table!(|b| b == b'{' || b == b'}' || b == b'>' || b == b'<');

static TSRX_CHILD_END_TABLE: SafeByteMatchTable =
    safe_byte_match_table!(|b| matches!(b, b'{' | b'}' | b'<' | b'@' | b'/'));

/// `JSXDoubleStringCharacters` ::
///   `JSXDoubleStringCharacter` `JSXDoubleStringCharactersopt`
/// `JSXDoubleStringCharacter` ::
///   `JSXStringCharacter` but not "
/// `JSXSingleStringCharacters` ::
///   `JSXSingleStringCharacter` `JSXSingleStringCharactersopt`
/// `JSXSingleStringCharacter` ::
///   `JSXStringCharacter` but not '
/// `JSXStringCharacter` ::
///   `SourceCharacter` but not one of `HTMLCharacterReference`
impl<C: Config> Lexer<'_, C> {
    /// Read JSX string literal.
    /// # SAFETY
    /// * `delimiter` must be an ASCII character.
    /// * Next char in `lexer.source` must be ASCII.
    pub(super) unsafe fn read_jsx_string_literal(&mut self, delimiter: u8) -> Kind {
        debug_assert!(delimiter.is_ascii());

        // Skip opening quote
        // SAFETY: Caller guarantees next byte is ASCII, so `.add(1)` is a UTF-8 char boundary
        let after_opening_quote = unsafe { self.source.position().add(1) };
        let remaining = self.source.str_from_pos_to_end(after_opening_quote);

        let len = memchr(delimiter, remaining.as_bytes());
        if let Some(len) = len {
            // SAFETY: `after_opening_quote` + `len` is position of delimiter.
            // Caller guarantees delimiter is ASCII, so 1 byte after it is a UTF-8 char boundary.
            let after_closing_quote = unsafe { after_opening_quote.add(len + 1) };
            self.source.set_position(after_closing_quote);
            Kind::Str
        } else {
            self.source.advance_to_end();
            self.error(diagnostics::unterminated_string(self.unterminated_range()));
            Kind::Eof
        }
    }

    pub(crate) fn next_jsx_child(&mut self) -> Token {
        self.token_start = self.offset();
        let kind = self.read_jsx_child();
        self.finish_next(kind)
    }

    /// [`JSXChild`](https://facebook.github.io/jsx/#prod-JSXChild)
    /// `JSXChild` :
    /// `JSXText`
    /// `JSXElement`
    /// `JSXFragment`
    /// { `JSXChildExpressionopt` }
    fn read_jsx_child(&mut self) -> Kind {
        match self.peek_byte() {
            Some(_) if self.source_type.is_tsrx() => self.read_tsrx_child(),
            Some(b'<') => {
                self.consume_char();
                Kind::LAngle
            }
            Some(b'{') => {
                self.consume_char();
                Kind::LCurly
            }
            Some(_) => {
                let next_byte = byte_search! {
                    lexer: self,
                    table: JSX_CHILD_END_TABLE,
                    handle_eof: {
                        return Kind::Eof;
                    },
                };

                if matches!(next_byte, b'<' | b'{') {
                    Kind::JSXText
                } else {
                    cold_branch(|| {
                        let start = self.offset();
                        self.error(diagnostics::unexpected_jsx_end(
                            Span::empty(start),
                            next_byte as char,
                            if next_byte == b'}' { "rbrace" } else { "gt" },
                        ));
                        Kind::Eof
                    })
                }
            }
            None => Kind::Eof,
        }
    }

    fn read_tsrx_child(&mut self) -> Kind {
        loop {
            let byte = byte_search! {
                lexer: self,
                table: TSRX_CHILD_END_TABLE,
                handle_eof: { return Kind::JSXText; },
            };
            let rest = self.source.remaining();
            let at_start = self.token_start == self.offset();
            let kind = match byte {
                b'{' => Kind::LCurly,
                b'<' if can_start_tag(&rest[1..]) => Kind::LAngle,
                b'@' if self.at_tsrx_directive() => Kind::At,
                b'/' if rest.starts_with("/*")
                    || (rest.starts_with("//") && self.at_line_comment(at_start)) =>
                {
                    if !at_start {
                        return Kind::JSXText;
                    }
                    let len = if let Some(body) = rest.strip_prefix("/*") {
                        let Some(end) = body.find("*/") else {
                            self.source.advance_to_end();
                            self.error(diagnostics::unterminated_multi_line_comment(
                                self.unterminated_range(),
                            ));
                            return Kind::Eof;
                        };
                        end + 4
                    } else {
                        rest.find(is_line_terminator).unwrap_or(rest.len())
                    };
                    self.consume_raw_prefix(len);
                    return Kind::TSRXComment;
                }
                b'}' => {
                    self.error(diagnostics::unexpected_jsx_end(
                        Span::empty(self.offset()),
                        '}',
                        "rbrace",
                    ));
                    return Kind::Eof;
                }
                _ => {
                    self.consume_char();
                    continue;
                }
            };
            if !at_start {
                return Kind::JSXText;
            }
            self.consume_char();
            return kind;
        }
    }

    fn at_line_comment(&self, at_start: bool) -> bool {
        let before = &self.source.whole()[..self.offset() as usize];
        (at_start && !before.ends_with("*/"))
            || before.ends_with(|ch| matches!(ch, ' ' | '\t') || is_line_terminator(ch))
    }

    fn consume_raw_prefix(&mut self, len: usize) {
        assert!(self.source.remaining().is_char_boundary(len));
        // SAFETY: checked that len is in bounds and ends on a UTF-8 boundary.
        self.source.set_position(unsafe { self.source.position().add(len) });
    }

    pub(crate) fn next_tsrx_raw_body(&mut self, tag: RawTag) -> Token {
        self.token_start = self.offset();
        let rest = self.source.remaining();
        let mut len = rest.len();
        for (start, _) in rest.match_indices("</") {
            let tail = &rest[start + 2..];
            let Some(name) = tail.get(..tag.name().len()) else { continue };
            if name == tag.name()
                && tail[name.len()..]
                    .trim_start_matches([' ', '\t', '\n', '\r', '\x0c'])
                    .starts_with('>')
            {
                len = start;
                break;
            }
            // HTML terminates script bodies case-insensitively, even inside strings.
            if matches!(tag, RawTag::Script) && name.eq_ignore_ascii_case("script") {
                let start =
                    self.token_start + u32::try_from(start).expect("source length fits in u32");
                self.error(diagnostics::tsrx_script_end_tag(Span::new(start, start + 8)));
            }
        }
        if len == 0 {
            return self.next_jsx_child();
        }
        self.consume_raw_prefix(len);
        self.finish_next(Kind::JSXText)
    }

    /// Expand the current `Ident` token for `JSXIdentifier`
    ///
    /// The current character is at `Ident`, continue reading for `JSXIdentifier` if it has a `-`
    ///
    /// `JSXIdentifier` :
    ///   `IdentifierStart`
    ///   `JSXIdentifier` `IdentifierPart`
    ///   `JSXIdentifier` [no `WhiteSpace` or Comment here] -
    #[inline] // Every `JSXIdentifier` checks for `-`. Few continue past it.
    pub(crate) fn continue_lex_jsx_identifier(&mut self, start: u32) -> Option<Token> {
        if self.peek_byte() != Some(b'-') {
            return None;
        }
        Some(self.continue_lex_jsx_identifier_at_dash(start))
    }

    /// Continue the `JSXIdentifier` which starts at `start`, from the `-` at the current position.
    fn continue_lex_jsx_identifier_at_dash(&mut self, start: u32) -> Token {
        debug_assert_eq!(self.peek_byte(), Some(b'-'));
        self.token_start = start;
        self.consume_char();

        // Consume bytes which are part of identifier tail
        let next_byte = byte_search! {
            lexer: self,
            table: NOT_ASCII_JSX_ID_CONTINUE_TABLE,
            handle_eof: {
                return self.finish_next_retokenized(Kind::Ident);
            },
        };

        // Found a matching byte.
        // Either end of identifier found, or a Unicode char.
        if !next_byte.is_ascii() {
            // Unicode chars are rare in identifiers, so cold branch to keep common path for ASCII
            // as fast as possible
            cold_path();
            while let Some(c) = self.peek_char() {
                if c == '-' || is_identifier_part(c) {
                    self.consume_char();
                } else {
                    break;
                }
            }
        }

        self.finish_next_retokenized(Kind::Ident)
    }
}

#[derive(Clone, Copy)]
pub enum RawTag {
    Script,
    Style,
}

impl RawTag {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Script => "script",
            Self::Style => "style",
        }
    }
}

pub fn can_start_tag(after_lt: &str) -> bool {
    if let Some(hex) = after_lt.strip_prefix("\\u") {
        let digits = if let Some(hex) = hex.strip_prefix('{') {
            let end = hex.bytes().take_while(u8::is_ascii_hexdigit).count();
            hex[end..].starts_with('}').then_some(&hex[..end])
        } else {
            hex.get(..4).filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        return digits
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .and_then(char::from_u32)
            .is_some_and(is_identifier_start);
    }
    after_lt.starts_with(|ch| matches!(ch, '/' | '>' | '{' | '@') || is_identifier_start(ch))
}
