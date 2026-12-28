//! Working out an arithmetic expression.

// its a tiny parser, the classic one: split the text into tokens, then one function per level of
// precedence. sum calls product, product calls unary, unary calls power, power calls atom. the
// deeper the function, the tighter it binds, so 2 + 3 * 4 works out without any precedence table.

use super::tokens::{Token, tokenize};

/// Longest expression accepted.
const MAX_EXPRESSION_BYTES: usize = 500;

/// Deepest nesting of parentheses and unary signs accepted.
const MAX_DEPTH: usize = 64;

/// Most decimal places round keeps.
const MAX_PLACES: f64 = 12.0;

/// Whole numbers below this are written out in full.
const MAX_WHOLE: f64 = 1e15;

/// The value of an arithmetic expression, or why it has none.
pub fn evaluate(expression: &str) -> Result<f64, String> {
    if expression.len() > MAX_EXPRESSION_BYTES {
        return Err(format!(
            "the expression is longer than {MAX_EXPRESSION_BYTES} characters"
        ));
    }
    let mut parser = Parser {
        tokens: tokenize(expression)?,
        position: 0,
        depth: 0,
    };
    let value = parser.sum()?;
    if parser.peek().is_some() {
        return Err("the expression has something left over after it ends".into());
    }
    if !value.is_finite() {
        return Err("the result is not a finite number".into());
    }
    Ok(value)
}

/// A value as a person writes it: whole numbers without a point, others to ten places.
pub fn format_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < MAX_WHOLE {
        return format!("{value:.0}");
    }
    let text = format!("{value:.10}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A recursive descent parser over the tokens of one expression.
struct Parser {
    tokens: Vec<Token>,
    /// Index of the next token.
    position: usize,
    /// How deep in parentheses and signs we are.
    depth: usize,
}

impl Parser {
    /// The next token, without taking it.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    /// Takes the next token when it is wanted.
    fn take(&mut self, wanted: &Token) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.position += 1;
        }
        found
    }

    /// Takes the next token when it is one of the operators.
    fn take_op(&mut self, ops: &[char]) -> Option<char> {
        match self.peek() {
            Some(Token::Op(op)) if ops.contains(op) => {
                let op = *op;
                self.position += 1;
                Some(op)
            }
            _ => None,
        }
    }

    // ((((((... 10000 times would go so deep that the stack overflows and takes the whole engine
    // down, not only this request.
    /// Works out inner one level deeper, refused past the limit.
    fn nested<T>(
        &mut self,
        inner: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("the expression nests too deeply".into());
        }
        let result = inner(self)?;
        self.depth -= 1;
        Ok(result)
    }

    /// Terms joined by + and -.
    fn sum(&mut self) -> Result<f64, String> {
        let mut value = self.product()?;
        while let Some(op) = self.take_op(&['+', '-']) {
            let right = self.product()?;
            value = if op == '+' {
                value + right
            } else {
                value - right
            };
        }
        Ok(value)
    }

    /// Factors joined by *, / and %.
    fn product(&mut self) -> Result<f64, String> {
        let mut value = self.unary()?;
        while let Some(op) = self.take_op(&['*', '/', '%']) {
            let right = self.unary()?;
            if right == 0.0 && op != '*' {
                return Err("division by zero".into());
            }
            value = match op {
                '*' => value * right,
                '/' => value / right,
                _ => value % right,
            };
        }
        Ok(value)
    }

    /// A signed power.
    fn unary(&mut self) -> Result<f64, String> {
        if let Some(op) = self.take_op(&['+', '-']) {
            let value = self.nested(Self::unary)?;
            return Ok(if op == '-' { -value } else { value });
        }
        self.power()
    }

    // 2^3^2 is 2^(3^2) = 512 and not 64. powers group from the right, thats why it calls itself
    // for the right side and doesnt loop like the others.
    /// An atom raised to a power, right associative.
    fn power(&mut self) -> Result<f64, String> {
        let base = self.atom()?;
        if self.take_op(&['^']).is_some() {
            let exponent = self.nested(Self::unary)?;
            return Ok(base.powf(exponent));
        }
        Ok(base)
    }

    /// A number, a constant, a call, or a parenthesised expression.
    fn atom(&mut self) -> Result<f64, String> {
        let token = self
            .peek()
            .cloned()
            .ok_or("the expression ends too early")?;
        self.position += 1;
        match token {
            Token::Number(number) => Ok(number),
            Token::Open => {
                let value = self.nested(Self::sum)?;
                self.require_close()?;
                Ok(value)
            }
            Token::Name(name) => self.named(&name),
            other => Err(format!("unexpected {}", describe(&other))),
        }
    }

    /// Requires a closing parenthesis.
    fn require_close(&mut self) -> Result<(), String> {
        if self.take(&Token::Close) {
            Ok(())
        } else {
            Err("a parenthesis is not closed".into())
        }
    }

    /// A constant, or a function applied to its arguments.
    fn named(&mut self, name: &str) -> Result<f64, String> {
        match name {
            "pi" => return Ok(std::f64::consts::PI),
            "e" => return Ok(std::f64::consts::E),
            _ => {}
        }
        if !self.take(&Token::Open) {
            return Err(format!("{name} is not a known constant"));
        }
        let args = self.nested(Self::arguments)?;
        self.require_close()?;
        apply(name, &args)
    }

    /// One or more values between commas.
    fn arguments(&mut self) -> Result<Vec<f64>, String> {
        let mut args = vec![self.sum()?];
        while self.take(&Token::Comma) {
            args.push(self.sum()?);
        }
        Ok(args)
    }
}

/// A function applied to its arguments.
fn apply(name: &str, args: &[f64]) -> Result<f64, String> {
    let one = |function: fn(f64) -> f64| match args {
        [value] => Ok(function(*value)),
        _ => Err(format!("{name} takes one number")),
    };
    match name {
        "sqrt" => one(f64::sqrt),
        "abs" => one(f64::abs),
        "floor" => one(f64::floor),
        "ceil" => one(f64::ceil),
        "ln" => one(f64::ln),
        "log" => one(f64::log10),
        "round" => match args {
            [value] => Ok(value.round()),
            [value, places] => {
                let scale = 10f64.powf(places.clamp(0.0, MAX_PLACES).round());
                Ok((value * scale).round() / scale)
            }
            _ => Err("round takes a number and, optionally, decimal places".into()),
        },
        "min" => Ok(args.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" => Ok(args.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        other => Err(format!("{other} is not a known function")),
    }
}

/// A token as words, for an error.
fn describe(token: &Token) -> String {
    match token {
        Token::Number(number) => format_number(*number),
        Token::Name(name) => name.clone(),
        Token::Op(character) => character.to_string(),
        Token::Open => "(".into(),
        Token::Close => ")".into(),
        Token::Comma => ",".into(),
    }
}
