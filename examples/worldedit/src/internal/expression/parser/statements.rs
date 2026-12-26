// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::Body;
use super::{ExpressionError, Op, Parser, Result, Statement};

impl Parser<'_, '_> {
    pub(super) fn statements(&mut self) -> Result<Vec<Statement>> {
        let mut list = Vec::new();
        while !matches!(self.peek().text, "" | "}" | "case" | "default") {
            list.push(self.statement()?);
        }
        if list.is_empty() {
            return Err(self.error("Expected a statement"));
        }
        Ok(list)
    }

    fn statement(&mut self) -> Result<Statement> {
        self.nested(Self::parse_statement)
    }

    fn body(&mut self) -> Result<Box<Statement>> {
        Ok(Box::new(self.statement()?))
    }

    fn loop_body(&mut self) -> Result<Body<Box<Statement>>> {
        Ok(Body {
            at: self.peek().at,
            code: self.body()?,
        })
    }

    fn case_body(&mut self) -> Result<Body<Vec<Statement>>> {
        Ok(Body {
            at: self.peek().at,
            code: self.statements()?,
        })
    }

    fn parse_statement(&mut self) -> Result<Statement> {
        let result = match self.peek().text {
            ";" => Statement::Empty,
            "{" => {
                self.bump();
                let inner = self.statements()?;
                self.expect("}")?;
                Statement::Group(inner)
            }
            "if" => {
                self.bump();
                let test = self.parenthesized()?;
                let yes = self.body()?;
                let no = if self.take("else") {
                    Some(self.body()?)
                } else {
                    None
                };
                Statement::Branch { test, yes, no }
            }
            "do" => {
                self.bump();
                let body = self.loop_body()?;
                self.expect("while")?;
                let test = self.parenthesized()?;
                Statement::Loop {
                    init: None,
                    test,
                    update: None,
                    body,
                    post_test: true,
                }
            }
            "while" => {
                self.bump();
                let test = self.parenthesized()?;
                Statement::Loop {
                    init: None,
                    test,
                    update: None,
                    body: self.loop_body()?,
                    post_test: false,
                }
            }
            "for" => self.for_loop()?,
            "switch" => self.selection()?,
            "break" => {
                self.bump();
                Statement::Break
            }
            "continue" => {
                self.bump();
                Statement::Continue
            }
            "return" => {
                self.bump();
                Statement::Return(self.expression()?)
            }
            _ => Statement::Value(self.expression()?),
        };
        self.take(";");
        Ok(result)
    }

    fn for_loop(&mut self) -> Result<Statement> {
        self.expect("for")?;
        self.expect("(")?;
        let init = self.expression()?;
        if self.take(",") {
            let Op::Store(slot, None, first) = self.code[init].op else {
                return Err(self.error("Expected range counter assignment"));
            };
            let last = self.expression()?;
            self.expect(")")?;
            Ok(Statement::Range {
                slot,
                first,
                last,
                body: self.loop_body()?,
            })
        } else {
            self.expect(";")?;
            let test = self.expression()?;
            self.expect(";")?;
            let update = self.expression()?;
            self.expect(")")?;
            Ok(Statement::Loop {
                init: Some(init),
                test,
                update: Some(update),
                body: self.loop_body()?,
                post_test: false,
            })
        }
    }

    fn selection(&mut self) -> Result<Statement> {
        self.expect("switch")?;
        let target = self.parenthesized()?;
        self.expect("{")?;
        let mut cases = Vec::new();
        let mut labels = std::collections::HashSet::new();
        let mut default = None;
        loop {
            if self.take("case") {
                let value: f64 = self
                    .peek()
                    .text
                    .parse()
                    .map_err(|_| self.error("Expected a constant case label"))?;
                self.bump();
                self.expect(":")?;
                if !labels.insert(value.to_bits()) {
                    return Err(ExpressionError::evaluation(
                        self.peek().at,
                        "Duplicate cases detected.",
                    ));
                }
                cases.push((value, self.case_body()?));
            } else if self.take("default") {
                self.expect(":")?;
                if default.is_some() {
                    return Err(ExpressionError::evaluation(
                        self.peek().at,
                        "Duplicate default cases detected.",
                    ));
                }
                default = Some(self.case_body()?);
            } else {
                return Err(self.error("Expected 'case' or 'default'"));
            }
            if self.take("}") {
                break;
            }
        }
        Ok(Statement::Switch {
            target,
            cases,
            default,
        })
    }
}
