//! Bounded scalar expressions. Names refer to earlier values by index, never to
//! files, host functions, wall time or random state.
use anyhow::{Context, Result, bail, ensure};

pub(super) type Names = std::collections::BTreeMap<String, usize>;

pub(super) const BUILTINS: [&str; 5] = ["t", "u", "frame", "tick", "pi"];

pub(super) struct Expr {
    line: usize,
    code: Vec<Op>,
}

enum Op {
    Value(f32),
    Read(usize),
    Unary(fn(f32) -> f32),
    Binary(fn(f32, f32) -> f32),
}

pub(super) fn ease(x: f32) -> f32 {
    let a = x.clamp(0., 1.);
    a * a * (3. - 2. * a)
}

impl Expr {
    pub(super) fn eval(&self, vars: &[f32]) -> Result<f32> {
        // Only nesting consumes evaluation stack. A flat sum can be arbitrarily long.
        let mut stack = [0_f32; 24];
        let mut n = 0;
        for op in &self.code {
            let value = match *op {
                Op::Value(x) => x,
                Op::Read(i) => vars[i],
                Op::Unary(f) => {
                    n -= 1;
                    f(stack[n])
                }
                Op::Binary(f) => {
                    n -= 2;
                    f(stack[n], stack[n + 1])
                }
            };
            ensure!(
                value.is_finite(),
                "line {}: non-finite expression (check division by zero)",
                self.line
            );
            ensure!(
                n < stack.len(),
                "line {}: expression stack overflow",
                self.line
            );
            stack[n] = value;
            n += 1;
        }
        Ok(stack[0])
    }
}

struct Parser<'a> {
    text: &'a str,
    vars: &'a Names,
    code: Vec<Op>,
}

impl Parser<'_> {
    fn eat(&mut self, token: char) -> bool {
        self.text = self.text.trim_start();
        if let Some(rest) = self.text.strip_prefix(token) {
            self.text = rest;
            true
        } else {
            false
        }
    }

    fn expression(&mut self, min: u8, depth: u8) -> Result<()> {
        ensure!(depth < 24, "expression is nested too deeply");
        if self.eat('-') {
            self.expression(3, depth + 1)?;
            self.code.push(Op::Unary(|x| -x));
        } else if self.eat('(') {
            self.expression(0, depth + 1)?;
            ensure!(self.eat(')'), "missing ')'");
        } else if self
            .text
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
            let end = self
                .text
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(self.text.len());
            let value = self.text[..end].parse::<f32>().context("invalid decimal")?;
            ensure!(value.is_finite(), "number too large");
            self.text = &self.text[end..];
            self.code.push(Op::Value(value));
        } else {
            let end = self
                .text
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(self.text.len());
            let name = &self.text[..end];
            ensure!(
                !name.is_empty(),
                "expected a number, name or '(' near '{}'",
                self.text
            );
            self.text = &self.text[end..];
            if self.eat('(') {
                self.expression(0, depth + 1)?;
                let op = match name {
                    "sin" => Op::Unary(f32::sin),
                    "cos" => Op::Unary(f32::cos),
                    "abs" => Op::Unary(f32::abs),
                    "floor" => Op::Unary(f32::floor),
                    "ease" => Op::Unary(ease),
                    "min" | "max" => {
                        ensure!(self.eat(','), "{name} needs two arguments");
                        self.expression(0, depth + 1)?;
                        Op::Binary(if name == "min" { f32::min } else { f32::max })
                    }
                    _ => bail!("unknown function '{name}'"),
                };
                ensure!(self.eat(')'), "expected ')' after {name}");
                self.code.push(op);
            } else {
                let slot = self
                    .vars
                    .get(name)
                    .copied()
                    .with_context(|| format!("unknown name '{name}'"))?;
                self.code.push(Op::Read(slot));
            }
        }
        loop {
            self.text = self.text.trim_start();
            let (prec, op) = match self.text.as_bytes().first() {
                Some(b'+') => (1, Op::Binary(|a, b| a + b)),
                Some(b'-') => (1, Op::Binary(|a, b| a - b)),
                Some(b'*') => (2, Op::Binary(|a, b| a * b)),
                Some(b'/') => (2, Op::Binary(|a, b| a / b)),
                Some(b'%') => (2, Op::Binary(|a, b| a % b)),
                _ => break,
            };
            if prec < min {
                break;
            }
            self.text = &self.text[1..];
            self.expression(prec + 1, depth + 1)?;
            self.code.push(op);
        }
        Ok(())
    }
}

/// Commas separate components. A bar can group coordinates for readability.
pub(super) fn parse<const N: usize>(line: usize, text: &str, vars: &Names) -> Result<[Expr; N]> {
    let mut p = Parser {
        text,
        vars,
        code: vec![],
    };
    let mut values = Vec::with_capacity(N);
    for i in 0..N {
        if i > 0 {
            ensure!(
                p.eat(',') || p.eat('|'),
                "expected {N} components separated by ',' or '|'"
            );
        }
        p.expression(0, 0)?;
        values.push(Expr {
            line,
            code: std::mem::take(&mut p.code),
        });
    }
    ensure!(
        p.text.is_empty(),
        "unexpected text after {N} components: '{}'",
        p.text
    );
    Ok(values.try_into().ok().unwrap())
}
