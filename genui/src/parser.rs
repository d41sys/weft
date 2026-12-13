//! Recursive-descent streaming parser for the Weft generative UI DSL.

use crate::ast::{
    Diagnostic, DiagnosticKind, Document, Expr, ParserLimits, Span, Statement, StatementTarget,
};
use crate::lexer::{Token, TokenKind, lex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Delim {
    Paren,
    Bracket,
    Brace,
}

/// Parses a complete DSL source string (non-streaming).
pub fn parse_document(source: &str, limits: ParserLimits) -> Document {
    parse_with_mode(source, false, limits)
}

/// Parses a partial or streaming DSL source prefix with structural auto-closing.
pub fn parse_partial_document(source: &str, limits: ParserLimits) -> Document {
    parse_with_mode(source, true, limits)
}

/// Internal entry point shared by complete and streaming parsing.
pub(crate) fn parse_with_mode(source: &str, streaming: bool, limits: ParserLimits) -> Document {
    let lex_out = lex(source, streaming, limits);
    let mut parser = Parser {
        tokens: lex_out.tokens,
        idx: 0,
        streaming,
        limits,
        incomplete: lex_out.incomplete,
        diagnostics: lex_out.diagnostics,
        open_delims: Vec::new(),
    };
    parser.parse_program()
}

struct Parser {
    tokens: Vec<Token>,
    idx: usize,
    streaming: bool,
    limits: ParserLimits,
    incomplete: bool,
    diagnostics: Vec<Diagnostic>,
    open_delims: Vec<Delim>,
}

impl Parser {
    fn parse_program(&mut self) -> Document {
        let mut statements = Vec::new();
        while !self.is_eof() {
            self.skip_statement_trivia();
            if self.is_eof() {
                break;
            }
            if statements.len() >= self.limits.max_statements {
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::StatementLimit,
                    Some(self.peek().span),
                    format!(
                        "statement count exceeded limit of {}",
                        self.limits.max_statements
                    ),
                ));
                break;
            }
            if let Some(stmt) = self.parse_statement() {
                statements.push(stmt);
            }
        }
        Document {
            statements,
            incomplete: self.incomplete,
            diagnostics: std::mem::take(&mut self.diagnostics),
        }
    }

    fn parse_statement(&mut self) -> Option<Statement> {
        let start_span = self.peek().span;
        let target = match &self.peek().kind {
            TokenKind::Ident(name) => {
                let n = name.clone();
                self.advance();
                StatementTarget::Ident(n)
            }
            TokenKind::StateIdent(name) => {
                let n = name.clone();
                self.advance();
                StatementTarget::State(n)
            }
            TokenKind::Pending if self.streaming => {
                self.advance();
                self.incomplete = true;
                return None;
            }
            _ => {
                if self.streaming && self.only_trivia_until_eof_after_current() {
                    self.advance();
                    self.incomplete = true;
                    return None;
                }
                let span = self.peek().span;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("expected identifier or $state on LHS".to_string()),
                    Some(span),
                    "expected identifier or $state on left-hand side of assignment",
                ));
                self.recover_to_next_statement();
                return None;
            }
        };

        // Partial LHS at EOF while streaming: silently omit without clobbering prior def.
        if self.is_eof() {
            if self.streaming {
                self.incomplete = true;
                return None;
            }
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected '=' after identifier".to_string()),
                Some(start_span),
                "expected '=' after identifier",
            ));
            return None;
        }

        if !matches!(self.peek().kind, TokenKind::Eq) {
            if self.streaming
                && matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof)
                && self.only_trivia_until_eof()
            {
                self.incomplete = true;
                self.skip_statement_trivia();
                return None;
            }
            let span = self.peek().span;
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected '=' in assignment".to_string()),
                Some(span),
                "expected '=' after assignment target",
            ));
            self.recover_to_next_statement();
            return None;
        }
        self.advance(); // consume '='

        // Continuation allowed after '='.
        self.skip_newlines();
        if self.is_eof() {
            if self.streaming {
                self.incomplete = true;
                return None;
            }
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected expression after '='".to_string()),
                Some(start_span),
                "expected expression after '='",
            ));
            return None;
        }

        let expr = self.parse_expr(0);
        if self.streaming && matches!(expr, Expr::Pending) && self.is_eof() {
            // Bare `foo = -` or `foo = @` at EOF: omit statement cleanly until RHS forms.
            self.incomplete = true;
            return None;
        }
        let end = self.prev_end(start_span.end);

        // Consume optional semicolon or trailing newline.
        if matches!(self.peek().kind, TokenKind::Semicolon) {
            self.advance();
        }
        if !self.is_eof()
            && !matches!(self.peek().kind, TokenKind::Newline)
            && !self.starts_next_statement()
        {
            // If unexpected tokens remain on the same line at depth 0, recover cleanly.
            if self.streaming && matches!(self.peek().kind, TokenKind::Pending) {
                self.advance();
                self.incomplete = true;
            } else if matches!(self.peek().kind, TokenKind::Semicolon) {
                self.advance();
            } else {
                let span = self.peek().span;
                self.diagnostics.push(Diagnostic::warning(
                    DiagnosticKind::SyntaxError(
                        "unexpected trailing token on statement".to_string(),
                    ),
                    Some(span),
                    "unexpected trailing token after statement expression",
                ));
                self.recover_to_next_statement();
            }
        }

        Some(Statement {
            target,
            expr,
            span: Span::new(start_span.start, end),
        })
    }

    fn parse_expr(&mut self, depth: usize) -> Expr {
        if depth >= self.limits.max_depth {
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::DepthLimit,
                Some(self.peek().span),
                format!(
                    "expression nesting exceeded limit of {}",
                    self.limits.max_depth
                ),
            ));
            self.recover_expr_token();
            return Expr::Null;
        }
        self.parse_ternary(depth)
    }

    fn parse_ternary(&mut self, depth: usize) -> Expr {
        let cond = self.parse_postfix(depth);

        // Allow `?` either immediately or on the next non-blank line.
        if !self.peek_across_newlines_is(&TokenKind::Question) {
            return cond;
        }
        self.skip_newlines();
        self.advance(); // consume '?'
        self.skip_newlines();

        if self.is_eof() || self.is_expr_ender() {
            if self.streaming {
                self.incomplete = true;
                return Expr::Pending;
            }
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected expression after '?'".to_string()),
                Some(self.peek().span),
                "expected expression after '?' in ternary",
            ));
            return Expr::Null;
        }

        let then_branch = self.parse_expr(depth + 1);

        if !self.peek_across_newlines_is(&TokenKind::Colon) {
            if self.streaming {
                self.incomplete = true;
                return Expr::Ternary {
                    cond: Box::new(cond),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(Expr::Null),
                };
            }
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected ':' in ternary expression".to_string()),
                Some(self.peek().span),
                "expected ':' in ternary expression",
            ));
            return Expr::Ternary {
                cond: Box::new(cond),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(Expr::Null),
            };
        }
        self.skip_newlines();
        self.advance(); // consume ':'
        self.skip_newlines();

        if self.is_eof() || self.is_expr_ender() {
            if self.streaming {
                self.incomplete = true;
                return Expr::Ternary {
                    cond: Box::new(cond),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(Expr::Null),
                };
            }
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected expression after ':'".to_string()),
                Some(self.peek().span),
                "expected else expression after ':'",
            ));
            return Expr::Ternary {
                cond: Box::new(cond),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(Expr::Null),
            };
        }

        let else_branch = self.parse_expr(depth + 1);
        Expr::Ternary {
            cond: Box::new(cond),
            then_branch: Box::new(then_branch),
            else_branch: Box::new(else_branch),
        }
    }

    fn parse_postfix(&mut self, depth: usize) -> Expr {
        let mut expr = self.parse_primary(depth);
        let mut chain_len = 0usize;
        loop {
            if self.in_delims() {
                self.skip_newlines();
            }
            match self.peek().kind {
                TokenKind::Dot => {
                    chain_len += 1;
                    if chain_len > self.limits.max_depth {
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::DepthLimit,
                            Some(self.peek().span),
                            format!(
                                "member access chain exceeded depth limit of {}",
                                self.limits.max_depth
                            ),
                        ));
                        self.advance();
                        break;
                    }
                    self.advance(); // consume '.'
                    self.skip_newlines();
                    match &self.peek().kind {
                        TokenKind::Ident(f) | TokenKind::UpperIdent(f) => {
                            let field = f.clone();
                            self.advance();
                            expr = Expr::Member {
                                object: Box::new(expr),
                                field,
                            };
                        }
                        TokenKind::Eof if self.streaming => {
                            self.incomplete = true;
                            return Expr::Pending;
                        }
                        _ => {
                            if self.streaming && self.is_eof() {
                                self.incomplete = true;
                                return Expr::Pending;
                            }
                            self.diagnostics.push(Diagnostic::error(
                                DiagnosticKind::SyntaxError(
                                    "expected field name after '.'".to_string(),
                                ),
                                Some(self.peek().span),
                                "expected field name after '.'",
                            ));
                            break;
                        }
                    }
                }
                TokenKind::LBracket => {
                    chain_len += 1;
                    if chain_len > self.limits.max_depth {
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::DepthLimit,
                            Some(self.peek().span),
                            format!(
                                "index access chain exceeded depth limit of {}",
                                self.limits.max_depth
                            ),
                        ));
                        self.advance();
                        break;
                    }
                    self.advance(); // consume '['
                    self.open_delims.push(Delim::Bracket);
                    self.skip_newlines();
                    if self.is_eof() {
                        self.open_delims.pop();
                        if self.streaming {
                            self.incomplete = true;
                            return Expr::Pending;
                        }
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::SyntaxError("unclosed '['".to_string()),
                            Some(self.peek().span),
                            "unclosed index bracket '['",
                        ));
                        break;
                    }
                    if matches!(self.peek().kind, TokenKind::RBracket) {
                        self.advance();
                        self.open_delims.pop();
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::SyntaxError("empty index expression".to_string()),
                            Some(self.peek().span),
                            "empty index expression '[]'",
                        ));
                        expr = Expr::Index {
                            object: Box::new(expr),
                            index: Box::new(Expr::Null),
                        };
                        continue;
                    }
                    let index = self.parse_expr(depth + 1);
                    self.skip_newlines();
                    if matches!(self.peek().kind, TokenKind::RBracket) {
                        self.advance();
                        self.open_delims.pop();
                    } else if self.streaming && self.is_eof() {
                        self.open_delims.pop();
                        self.incomplete = true;
                        return Expr::Pending;
                    } else {
                        self.open_delims.pop();
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::SyntaxError("expected ']'".to_string()),
                            Some(self.peek().span),
                            "expected closing ']' for index access",
                        ));
                    }
                    expr = Expr::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                _ => break,
            }
        }
        expr
    }

    fn parse_primary(&mut self, depth: usize) -> Expr {
        if self.in_delims() {
            self.skip_newlines();
        }
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Null => {
                self.advance();
                Expr::Null
            }
            TokenKind::Bool(b) => {
                self.advance();
                Expr::Bool(b)
            }
            TokenKind::Number(n) => {
                self.advance();
                Expr::Number(n)
            }
            TokenKind::String(s) => {
                self.advance();
                Expr::String(s)
            }
            TokenKind::Ident(name) => {
                self.advance();
                Expr::Ident(name)
            }
            TokenKind::StateIdent(name) => {
                self.advance();
                Expr::State(name)
            }
            TokenKind::Pending => {
                self.advance();
                self.incomplete = true;
                Expr::Pending
            }
            TokenKind::UpperIdent(name) => {
                self.advance();
                if matches!(self.peek().kind, TokenKind::LParen) {
                    let args = self.parse_arg_list(depth + 1);
                    Expr::Component { name, args }
                } else if self.streaming && self.is_eof() {
                    self.incomplete = true;
                    Expr::Pending
                } else {
                    // Bare UpperIdent without parens (e.g. incomplete call or string-like enum).
                    Expr::Component {
                        name,
                        args: Vec::new(),
                    }
                }
            }
            TokenKind::BuiltinIdent(name) => {
                self.advance();
                if matches!(self.peek().kind, TokenKind::LParen) {
                    let args = self.parse_arg_list(depth + 1);
                    Expr::Builtin { name, args }
                } else if self.streaming && self.is_eof() {
                    self.incomplete = true;
                    Expr::Pending
                } else {
                    Expr::Builtin {
                        name,
                        args: Vec::new(),
                    }
                }
            }
            TokenKind::LParen => {
                self.advance();
                self.open_delims.push(Delim::Paren);
                self.skip_newlines();
                if self.is_eof() {
                    self.open_delims.pop();
                    if self.streaming {
                        self.incomplete = true;
                        return Expr::Pending;
                    }
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("unclosed '('".to_string()),
                        Some(tok.span),
                        "unclosed '('",
                    ));
                    return Expr::Null;
                }
                let inner = self.parse_expr(depth + 1);
                self.skip_newlines();
                if matches!(self.peek().kind, TokenKind::RParen) {
                    self.advance();
                    self.open_delims.pop();
                } else if self.streaming && self.is_eof() {
                    self.open_delims.pop();
                    self.incomplete = true;
                } else {
                    self.open_delims.pop();
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("expected ')'".to_string()),
                        Some(self.peek().span),
                        "expected ')' after parenthesized expression",
                    ));
                }
                inner
            }
            TokenKind::LBracket => self.parse_array(depth + 1),
            TokenKind::LBrace => self.parse_object(depth + 1),
            TokenKind::Eof if self.streaming => {
                self.incomplete = true;
                Expr::Pending
            }
            _ => {
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("unexpected token in expression".to_string()),
                    Some(tok.span),
                    "unexpected token in expression",
                ));
                if !self.is_eof() && !self.is_expr_ender() {
                    self.advance();
                }
                Expr::Null
            }
        }
    }

    fn parse_arg_list(&mut self, depth: usize) -> Vec<Expr> {
        let open_span = self.peek().span;
        self.advance(); // consume '('
        self.open_delims.push(Delim::Paren);
        let mut args = Vec::new();
        let mut hit_limit = false;

        loop {
            self.skip_newlines();
            if matches!(self.peek().kind, TokenKind::RParen) {
                self.advance();
                self.open_delims.pop();
                break;
            }
            if self.starts_next_statement() {
                self.open_delims.pop();
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("unclosed argument list '('".to_string()),
                    Some(open_span),
                    "unclosed '(' before next statement",
                ));
                break;
            }
            if self.is_eof() {
                self.open_delims.pop();
                if self.streaming {
                    self.incomplete = true;
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("unclosed argument list '('".to_string()),
                        Some(open_span),
                        "unclosed '(' in call argument list",
                    ));
                }
                break;
            }

            let arg = self.parse_expr(depth);
            if args.len() < self.limits.max_collection_len {
                if !(self.streaming && matches!(arg, Expr::Pending) && self.is_eof()) {
                    args.push(arg);
                }
            } else if !hit_limit {
                hit_limit = true;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::CollectionLimit,
                    Some(self.peek().span),
                    format!(
                        "argument list exceeded limit of {}",
                        self.limits.max_collection_len
                    ),
                ));
            }

            self.skip_newlines();
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.advance();
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RParen) {
                self.advance();
                self.open_delims.pop();
                break;
            }
            if self.starts_next_statement() {
                self.open_delims.pop();
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("expected ')'".to_string()),
                    Some(open_span),
                    "unclosed '(' before next statement",
                ));
                break;
            }
            if self.is_eof() {
                self.open_delims.pop();
                if self.streaming {
                    self.incomplete = true;
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("expected ')'".to_string()),
                        Some(open_span),
                        "expected ')' to close argument list",
                    ));
                }
                break;
            }
            // Recover from missing comma / malformed arg inside parens.
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected ',' or ')' in argument list".to_string()),
                Some(self.peek().span),
                "expected ',' or ')' in argument list",
            ));
            self.advance();
        }
        args
    }

    fn parse_array(&mut self, depth: usize) -> Expr {
        let open_span = self.peek().span;
        self.advance(); // consume '['
        self.open_delims.push(Delim::Bracket);
        let mut items = Vec::new();
        let mut hit_limit = false;

        loop {
            self.skip_newlines();
            if matches!(self.peek().kind, TokenKind::RBracket) {
                self.advance();
                self.open_delims.pop();
                break;
            }
            if self.starts_next_statement() {
                self.open_delims.pop();
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("unclosed array '['".to_string()),
                    Some(open_span),
                    "unclosed '[' before next statement",
                ));
                break;
            }
            if self.is_eof() {
                self.open_delims.pop();
                if self.streaming {
                    self.incomplete = true;
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("unclosed array '['".to_string()),
                        Some(open_span),
                        "unclosed '[' in array literal",
                    ));
                }
                break;
            }

            let item = self.parse_expr(depth);
            if items.len() < self.limits.max_collection_len {
                if !(self.streaming && matches!(item, Expr::Pending) && self.is_eof()) {
                    items.push(item);
                }
            } else if !hit_limit {
                hit_limit = true;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::CollectionLimit,
                    Some(self.peek().span),
                    format!(
                        "array literal exceeded limit of {}",
                        self.limits.max_collection_len
                    ),
                ));
            }

            self.skip_newlines();
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.advance();
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RBracket) {
                self.advance();
                self.open_delims.pop();
                break;
            }
            if self.starts_next_statement() {
                self.open_delims.pop();
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("expected ']'".to_string()),
                    Some(open_span),
                    "unclosed '[' before next statement",
                ));
                break;
            }
            if self.is_eof() {
                self.open_delims.pop();
                if self.streaming {
                    self.incomplete = true;
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("expected ']'".to_string()),
                        Some(open_span),
                        "expected ']' to close array literal",
                    ));
                }
                break;
            }
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected ',' or ']' in array".to_string()),
                Some(self.peek().span),
                "expected ',' or ']' in array literal",
            ));
            self.advance();
        }
        Expr::Array(items)
    }

    fn parse_object(&mut self, depth: usize) -> Expr {
        let open_span = self.peek().span;
        self.advance(); // consume '{'
        self.open_delims.push(Delim::Brace);
        let mut entries = Vec::new();
        let mut hit_limit = false;

        loop {
            self.skip_newlines();
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.advance();
                self.open_delims.pop();
                break;
            }
            if self.starts_next_statement() {
                self.open_delims.pop();
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("unclosed object '{'".to_string()),
                    Some(open_span),
                    "unclosed '{' before next statement",
                ));
                break;
            }
            if self.is_eof() {
                self.open_delims.pop();
                if self.streaming {
                    self.incomplete = true;
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("unclosed object '{'".to_string()),
                        Some(open_span),
                        "unclosed '{' in object literal",
                    ));
                }
                break;
            }

            let key = match &self.peek().kind {
                TokenKind::Ident(k) | TokenKind::UpperIdent(k) | TokenKind::String(k) => {
                    let s = k.clone();
                    self.advance();
                    s
                }
                TokenKind::Pending if self.streaming => {
                    self.advance();
                    self.open_delims.pop();
                    self.incomplete = true;
                    break;
                }
                _ => {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("expected object key".to_string()),
                        Some(self.peek().span),
                        "expected identifier or string key in object literal",
                    ));
                    self.advance();
                    continue;
                }
            };

            self.skip_newlines();
            if !matches!(self.peek().kind, TokenKind::Colon) {
                if self.streaming && self.is_eof() {
                    // Partial `{k` at EOF: drop incomplete entry cleanly.
                    self.open_delims.pop();
                    self.incomplete = true;
                    break;
                }
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("expected ':' after object key".to_string()),
                    Some(self.peek().span),
                    "expected ':' after object key",
                ));
                if matches!(self.peek().kind, TokenKind::Comma) {
                    self.advance();
                }
                continue;
            }
            self.advance(); // consume ':'
            self.skip_newlines();

            if self.is_eof() || matches!(self.peek().kind, TokenKind::RBrace) {
                if self.streaming && self.is_eof() {
                    // Partial `{k:` at EOF: drop incomplete entry cleanly (do not emit bogus null).
                    self.open_delims.pop();
                    self.incomplete = true;
                    break;
                }
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("expected value after ':'".to_string()),
                    Some(self.peek().span),
                    "expected value after ':' in object literal",
                ));
                continue;
            }

            let value = self.parse_expr(depth);
            if self.streaming && matches!(value, Expr::Pending) && self.is_eof() {
                self.open_delims.pop();
                self.incomplete = true;
                break;
            }
            if entries.len() < self.limits.max_collection_len {
                entries.push((key, value));
            } else if !hit_limit {
                hit_limit = true;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::CollectionLimit,
                    Some(self.peek().span),
                    format!(
                        "object literal exceeded limit of {}",
                        self.limits.max_collection_len
                    ),
                ));
            }

            self.skip_newlines();
            if matches!(self.peek().kind, TokenKind::Comma) {
                self.advance();
                continue;
            }
            if matches!(self.peek().kind, TokenKind::RBrace) {
                self.advance();
                self.open_delims.pop();
                break;
            }
            if self.starts_next_statement() {
                self.open_delims.pop();
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::SyntaxError("expected '}'".to_string()),
                    Some(open_span),
                    "unclosed '{' before next statement",
                ));
                break;
            }
            if self.is_eof() {
                self.open_delims.pop();
                if self.streaming {
                    self.incomplete = true;
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::SyntaxError("expected '}'".to_string()),
                        Some(open_span),
                        "expected '}' to close object literal",
                    ));
                }
                break;
            }
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::SyntaxError("expected ',' or '}' in object".to_string()),
                Some(self.peek().span),
                "expected ',' or '}' in object literal",
            ));
            self.advance();
        }
        Expr::Object(entries)
    }

    fn in_delims(&self) -> bool {
        !self.open_delims.is_empty()
    }

    fn starts_next_statement(&self) -> bool {
        matches!(
            self.tokens.get(self.idx).map(|t| &t.kind),
            Some(TokenKind::Ident(_) | TokenKind::StateIdent(_))
        ) && matches!(
            self.tokens.get(self.idx + 1).map(|t| &t.kind),
            Some(TokenKind::Eq)
        )
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.idx)
            .unwrap_or_else(|| self.tokens.last().expect("lexer always emits Eof"))
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn advance(&mut self) -> &Token {
        if !self.is_eof() {
            self.idx += 1;
        }
        self.tokens
            .get(self.idx.saturating_sub(1))
            .unwrap_or_else(|| self.tokens.last().expect("lexer always emits Eof"))
    }

    fn prev_end(&self, fallback: usize) -> usize {
        if self.idx > 0 {
            self.tokens[self.idx - 1].span.end
        } else {
            fallback
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek().kind, TokenKind::Newline) {
            self.advance();
        }
    }

    fn skip_statement_trivia(&mut self) {
        while matches!(self.peek().kind, TokenKind::Newline | TokenKind::Semicolon) {
            self.advance();
        }
    }

    fn peek_across_newlines_is(&self, target: &TokenKind) -> bool {
        let mut i = self.idx;
        while let Some(tok) = self.tokens.get(i) {
            if matches!(tok.kind, TokenKind::Newline) {
                i += 1;
                continue;
            }
            return &tok.kind == target;
        }
        false
    }

    fn only_trivia_until_eof(&self) -> bool {
        let mut i = self.idx;
        while let Some(tok) = self.tokens.get(i) {
            match tok.kind {
                TokenKind::Newline | TokenKind::Semicolon => i += 1,
                TokenKind::Eof => return true,
                _ => return false,
            }
        }
        true
    }

    fn only_trivia_until_eof_after_current(&self) -> bool {
        let mut i = self.idx + 1;
        while let Some(tok) = self.tokens.get(i) {
            match tok.kind {
                TokenKind::Newline | TokenKind::Semicolon => i += 1,
                TokenKind::Eof => return true,
                _ => return false,
            }
        }
        true
    }

    fn is_expr_ender(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::Eof
                | TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
                | TokenKind::Comma
                | TokenKind::Semicolon
        ) || (!self.in_delims() && matches!(self.peek().kind, TokenKind::Newline))
    }

    fn recover_expr_token(&mut self) {
        if !self.is_eof() && !self.is_expr_ender() {
            self.advance();
        }
    }

    fn recover_to_next_statement(&mut self) {
        while !self.is_eof() && !matches!(self.peek().kind, TokenKind::Newline) {
            self.advance();
        }
        if matches!(self.peek().kind, TokenKind::Newline) {
            self.advance();
        }
    }
}
