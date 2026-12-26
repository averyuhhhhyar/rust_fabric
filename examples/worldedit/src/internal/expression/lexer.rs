// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Tokens from WorldEdit's Expression.g4. The grammar is ASCII and reports
//! the first rejected character, so every scanned byte has one UTF-16 unit.
use super::{ErrorKind, ExpressionError, Result};

#[derive(Clone, Copy, Debug)]
pub(super) struct Token<'a> {
    pub text: &'a str,
    pub at: i32,
}

impl Token<'_> {
    pub fn name(self) -> bool {
        self.text
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            && !matches!(
                self.text,
                "if" | "else"
                    | "while"
                    | "do"
                    | "for"
                    | "break"
                    | "continue"
                    | "return"
                    | "switch"
                    | "case"
                    | "default"
            )
    }
}

fn digits(bytes: &[u8], i: &mut usize) {
    while bytes.get(*i).is_some_and(u8::is_ascii_digit) {
        *i += 1;
    }
}

fn number(bytes: &[u8], i: &mut usize) {
    digits(bytes, i);
    if bytes.get(*i) == Some(&b'.') && bytes.get(*i + 1).is_some_and(u8::is_ascii_digit) {
        *i += 1;
        digits(bytes, i);
    }
    if matches!(bytes.get(*i), Some(b'e' | b'E')) {
        let mut next = *i + 1;
        if matches!(bytes.get(next), Some(b'+' | b'-')) {
            next += 1;
        }
        if bytes.get(next).is_some_and(u8::is_ascii_digit) {
            digits(bytes, &mut next);
            *i = next;
        }
    }
}

pub(super) fn lex(input: &str) -> Result<Vec<Token<'_>>> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut line_start = 0;
    while i < bytes.len() {
        let at = i;
        let column = (i - line_start) as i32;
        match bytes[i] {
            b'\n' => {
                i += 1;
                line_start = i;
                continue;
            }
            b' ' | b'\t' | b'\r' | 12 => {
                i += 1;
                continue;
            }
            b'a'..=b'z' | b'A'..=b'Z' => {
                i += 1;
                while bytes
                    .get(i)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
                {
                    i += 1;
                }
            }
            c if c.is_ascii_digit()
                || (c == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)) =>
            {
                number(bytes, &mut i)
            }
            _ if matches!(
                bytes.get(i..i + 2),
                Some(
                    b"**"
                        | b"++"
                        | b"--"
                        | b"<<"
                        | b">>"
                        | b"+="
                        | b"-="
                        | b"*="
                        | b"/="
                        | b"%="
                        | b"^="
                        | b"=="
                        | b"!="
                        | b"~="
                        | b"<="
                        | b">="
                        | b"&&"
                        | b"||"
                )
            ) =>
            {
                i += 2;
            }
            c if b"+-*/%^=~<>,(){};?:!".contains(&c) => i += 1,
            _ => {
                return Err(ExpressionError::new(
                    ErrorKind::Lexer,
                    column,
                    format!(
                        "Lexer error at {}: token recognition error at: '{}'",
                        column + 1,
                        input[at..].chars().next().unwrap()
                    ),
                ));
            }
        }
        tokens.push(Token {
            text: &input[at..i],
            at: column,
        });
    }
    tokens.push(Token {
        text: "",
        at: (input.len() - line_start) as i32,
    });
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_exponents_have_optional_signs_and_operators_use_the_longest_match() {
        let tokens = lex("foo_1*=.5E+2+42**3-3e-2").unwrap();
        let names: Vec<_> = tokens.iter().map(|t| t.text).collect();
        assert_eq!(
            names,
            [
                "foo_1", "*=", ".5E+2", "+", "42", "**", "3", "-", "3e-2", ""
            ]
        );
        assert_eq!(lex("a.").unwrap_err().position, 1);
        assert_eq!(lex("x 😃").unwrap_err().position, 2);
    }
}
