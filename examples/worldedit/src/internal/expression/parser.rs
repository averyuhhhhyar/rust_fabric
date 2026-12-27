// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The expression grammar has left-associative power, prefix operators
//! tighter than power, and right-associative assignment and conditionals.
use super::{
    Binary, ErrorKind, Expr, ExpressionError, Function, Id, Locals, Op, Result, Statement, Unary,
    constant,
    lexer::{Token, lex},
};

mod diagnostics;
mod statements;

pub(super) fn parse(input: &str, slots: &mut Locals) -> Result<(Vec<Expr>, Vec<Statement>)> {
    let mut parser = Parser {
        tokens: lex(input)?,
        cursor: 0,
        slots,
        code: Vec::new(),
        depth: 0,
    };
    let statements = parser
        .program()
        .map_err(|original| parser.grammar_error().unwrap_or(original))?;
    Ok((parser.code, statements))
}

struct Parser<'a, 's> {
    tokens: Vec<Token<'a>>,
    cursor: usize,
    slots: &'s mut Locals,
    code: Vec<Expr>,
    depth: usize,
}

impl<'a> Parser<'a, '_> {
    fn program(&mut self) -> Result<Vec<Statement>> {
        self.validate_parentheses()?;
        let statements = self.statements()?;
        self.expect("")?;
        Ok(statements)
    }

    fn validate_parentheses(&self) -> Result<()> {
        let mut openings = Vec::new();
        for (index, token) in self.tokens.iter().enumerate() {
            match token.text {
                "(" => openings.push(index),
                ")" => {
                    let Some(start) = openings.pop() else {
                        return Err(Self::syntax(
                            token.at,
                            "extraneous input ')' expecting <EOF>",
                        ));
                    };
                    if index == start + 1 && (start == 0 || !self.tokens[start - 1].name()) {
                        return Err(Self::syntax(
                            token.at,
                            "no viable alternative at input '()'",
                        ));
                    }
                }
                _ => {}
            }
        }
        if let Some(&start) = openings.first() {
            let input: String = self.tokens[start..].iter().map(|t| t.text).collect();
            let end = self.tokens.last().expect("EOF token").at;
            return Err(Self::syntax(
                end,
                format!("no viable alternative at input '{input}'"),
            ));
        }
        Ok(())
    }

    fn syntax(at: i32, message: impl std::fmt::Display) -> ExpressionError {
        ExpressionError::new(
            ErrorKind::Parser,
            at,
            format!("Parser error at {}: {message}", at + 1),
        )
    }

    fn peek(&self) -> Token<'a> {
        self.tokens[self.cursor]
    }

    fn bump(&mut self) -> Token<'a> {
        let token = self.peek();
        if !token.text.is_empty() {
            self.cursor += 1;
        }
        token
    }

    fn take(&mut self, text: &str) -> bool {
        if self.peek().text != text {
            return false;
        }
        self.bump();
        true
    }

    fn error(&self, message: impl Into<String>) -> ExpressionError {
        Self::syntax(self.peek().at, message.into())
    }

    fn expect(&mut self, text: &str) -> Result<()> {
        if self.take(text) {
            Ok(())
        } else {
            Err(self.error(format!("Expected '{text}', got '{}'", self.peek().text)))
        }
    }

    fn push(&mut self, at: i32, op: Op) -> Id {
        let id = self.code.len();
        self.code.push(Expr { at, op });
        id
    }

    fn slot(&mut self, token: Token<'_>) -> Result<usize> {
        if !token.name() || constant(token.text).is_some() {
            return Err(ExpressionError::evaluation(
                token.at,
                format!("'{}' is not a variable", token.text),
            ));
        }
        Ok(self.slots.bind(token.text))
    }

    // Untrusted command expressions must not grow the native game thread's
    // stack without bound. Long, flat binary chains parse iteratively.
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= 64 {
            return Err(self.error("Expression nested too deeply"));
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }

    fn expression(&mut self) -> Result<Id> {
        self.precedence(1)
    }

    fn parenthesized(&mut self) -> Result<Id> {
        self.expect("(")?;
        let id = self.expression()?;
        self.expect(")")?;
        Ok(id)
    }

    fn precedence(&mut self, minimum: u8) -> Result<Id> {
        self.nested(|parser| parser.parse_level(minimum))
    }

    fn parse_level(&mut self, minimum: u8) -> Result<Id> {
        let start = self.peek();
        if minimum == 1 && start.name() {
            let op = self.tokens[self.cursor + 1].text;
            if matches!(op, "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "^=") {
                self.cursor += 2;
                let slot = self.slots.bind(start.text);
                let combine = Binary::parse(&op[..op.len() - 1]).map(|(binary, _)| binary);
                let source = self.expression()?;
                if constant(start.text).is_some() {
                    let detail = if combine.is_some() {
                        format!("'{}' is not a variable", start.text)
                    } else {
                        format!("Cannot overwrite non-variable '{}'", start.text)
                    };
                    let error = Box::new(ExpressionError::evaluation(start.at, detail));
                    return Ok(self.push(start.at, Op::InvalidAssignment { source, error }));
                }
                return Ok(self.push(start.at, Op::Store(slot, combine, source)));
            }
        }
        let mut left = self.primary()?;
        while let Some((operator, precedence)) = Binary::parse(self.peek().text) {
            if precedence < minimum {
                break;
            }
            self.bump();
            let right = self.precedence(precedence + 1)?;
            left = self.push(start.at, Op::Binary(operator, left, right));
        }
        if minimum <= 2 && self.take("?") {
            let yes = self.expression()?;
            self.expect(":")?;
            let no = self.precedence(2)?;
            left = self.push(start.at, Op::Conditional(left, yes, no));
        }
        Ok(left)
    }

    fn primary(&mut self) -> Result<Id> {
        let token = self.peek();
        let at = token.at;
        let mut id = match token.text {
            "++" | "--" => {
                self.bump();
                let target = self.bump();
                return self.increment(target, token, false);
            }
            "+" | "-" | "~" | "!" => {
                self.bump();
                let id = self.precedence(11)?;
                let op = match token.text {
                    "-" => Unary::Negate,
                    "~" => Unary::Complement,
                    "!" => Unary::Not,
                    _ => Unary::Positive,
                };
                return Ok(self.push(at, Op::Unary(op, id)));
            }
            "(" => self.parenthesized()?,
            _ if token.name() => {
                self.bump();
                if self.take("(") {
                    self.call(token)?
                } else if matches!(self.peek().text, "++" | "--") {
                    let op = self.bump();
                    self.increment(token, op, true)?
                } else if let Some(number) = constant(token.text) {
                    self.push(at, Op::Value(number))
                } else {
                    let Some(&slot) = self.slots.ids.get(token.text) else {
                        return Err(ExpressionError::evaluation(
                            at,
                            format!("Variable '{}' is not bound", token.text),
                        ));
                    };
                    self.push(at, Op::Variable(slot))
                }
            }
            _ => {
                let n = token
                    .text
                    .parse()
                    .map_err(|_| self.error("Expected an expression"))?;
                self.bump();
                self.push(at, Op::Value(n))
            }
        };
        while self.take("!") {
            id = self.push(at, Op::Unary(Unary::Factorial, id));
        }
        Ok(id)
    }

    fn increment(&mut self, target: Token<'_>, op: Token<'_>, postfix: bool) -> Result<Id> {
        let slot = self.slot(target)?;
        let delta = if op.text == "++" { 1. } else { -1. };
        Ok(self.push(
            target.at,
            Op::Increment {
                slot,
                delta,
                postfix,
            },
        ))
    }

    fn call(&mut self, token: Token<'_>) -> Result<Id> {
        let mut args = Vec::new();
        if !self.take(")") {
            loop {
                args.push(self.expression()?);
                if !self.take(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        let function = Function::resolve(token.text, args.len(), token.at)?;
        if matches!(function, Function::Swap | Function::Rotate) {
            for (parameter, &id) in args[..2].iter().enumerate() {
                if !matches!(self.code[id].op, Op::Variable(_)) {
                    return Err(ExpressionError::evaluation(
                        self.code[id].at,
                        format!(
                            "Function '{}' requires a variable in parameter {parameter}",
                            token.text
                        ),
                    ));
                }
            }
        }
        Ok(self.push(token.at, Op::Call(function, args)))
    }
}
