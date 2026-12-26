// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Reconstruct WorldEdit's ANTLR diagnostic for an incomplete operand or
//! invalid parenthesized expression. Only failed parses take this path.
use super::{Binary, ExpressionError, Parser, Token};

const OPERAND: &str = "{'+', '-', '~', '++', '--', '(', '!', NUMBER, ID}";
const CONTINUATION: &str = concat!(
    "{'+', '-', '*', '/', '%', POWER, '<<', '>>', '==', '!=', '~=', ",
    "'<', '<=', '>', '>=', '&&', '||', ')', '!'}"
);

enum Group {
    Condition,
    Loop,
    Expression,
    Arguments { multiple: bool },
}

fn value(token: Token<'_>) -> bool {
    token.name()
        || token
            .text
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
}

fn starts_expression(token: Token<'_>) -> bool {
    value(token) || matches!(token.text, "+" | "-" | "~" | "!" | "++" | "--" | "(")
}

impl Parser<'_, '_> {
    fn no_alternative(&self, start: usize, end: usize) -> ExpressionError {
        // The input fragment excludes whitespace. Its location is the first
        // offending token's column on its own line, even across newlines.
        let input: String = self.tokens[start..=end].iter().map(|t| t.text).collect();
        Self::syntax(
            self.tokens[end].at,
            format!("no viable alternative at input '{input}'"),
        )
    }

    #[cold]
    pub(super) fn grammar_error(&self) -> Option<ExpressionError> {
        let mut groups: Vec<(usize, Group)> = Vec::new();
        let mut operator = None;
        let mut after_value = false;
        for (i, &token) in self.tokens.iter().enumerate() {
            let previous = self.tokens[..i].last();
            let prior = previous.map_or("", |t| t.text);
            let text = token.text;
            let start = operator.take();
            if !starts_expression(token) {
                if let Some(op) = start {
                    let first = groups.first().map_or(op, |&(at, _)| at);
                    return Some(self.no_alternative(first, i));
                }
                if matches!(prior, "=" | "return" | ",") {
                    let found = if text.is_empty() { "<EOF>" } else { text };
                    return Some(Self::syntax(
                        token.at,
                        format!("mismatched input '{found}' expecting {OPERAND}"),
                    ));
                }
            }
            if let Some((_, group)) = groups.last_mut() {
                match group {
                    Group::Condition if text == "," => {
                        return Some(Self::syntax(
                            token.at,
                            format!("mismatched input ',' expecting {CONTINUATION}"),
                        ));
                    }
                    Group::Condition
                        if after_value
                            && (value(token) || text == ";")
                            && self.tokens.get(i + 1).is_some_and(|t| t.text == ")") =>
                    {
                        return Some(Self::syntax(
                            token.at,
                            format!("extraneous input '{text}' expecting ')'"),
                        ));
                    }
                    Group::Arguments { multiple } if text == "," => *multiple = true,
                    Group::Arguments { multiple: true } if text == ";" => {
                        return Some(Self::syntax(
                            token.at,
                            "extraneous input ';' expecting {',', ')'}",
                        ));
                    }
                    Group::Expression | Group::Arguments { .. } if matches!(text, ";" | ",") => {
                        return Some(self.no_alternative(groups[0].0, i));
                    }
                    _ => {}
                }
            }
            after_value = match text {
                "(" => {
                    let group = match prior {
                        "if" | "while" | "switch" => Group::Condition,
                        "for" => Group::Loop,
                        _ if previous.is_some_and(|t| t.name()) => {
                            Group::Arguments { multiple: false }
                        }
                        _ => Group::Expression,
                    };
                    groups.push((start.unwrap_or(i), group));
                    false
                }
                ")" => {
                    let (_, group) = groups.pop()?;
                    matches!(group, Group::Expression | Group::Arguments { .. })
                }
                "!" | "++" | "--" if after_value => true,
                "+" | "-" | "!" | "~" | "++" | "--" => {
                    operator = Some(start.unwrap_or(i));
                    false
                }
                text if Binary::parse(text).is_some() => {
                    operator = Some(i.saturating_sub(1));
                    false
                }
                _ => value(token),
            };
        }
        None
    }
}
