//! Splitting an expression into numbers, names and signs.

use std::iter::Peekable;
use std::str::Chars;

/// One piece of an expression.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    Number(f64),
    Name(String),
    Op(char),
    Open,
    Close,
    Comma,
}

/// The tokens of an expression, or the first character that does not belong in one.
pub(super) fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let mut chars = text.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(&character) = chars.peek() {
        if character.is_whitespace() {
            chars.next();
        } else if character.is_ascii_digit() || character == '.' {
            tokens.push(Token::Number(read_number(&mut chars)?));
        } else if character.is_ascii_alphabetic() {
            tokens.push(Token::Name(read_name(&mut chars)));
        } else {
            tokens.push(sign(character)?);
            chars.next();
        }
    }
    Ok(tokens)
}

/// A number, with _ allowed between digits: 1_000 is 1000.
fn read_number(chars: &mut Peekable<Chars<'_>>) -> Result<f64, String> {
    let written = take_while(chars, |character| {
        character.is_ascii_digit() || character == '.' || character == '_'
    });
    let digits = written.replace('_', "");
    digits
        .parse()
        .map_err(|_| format!("{digits} is not a number"))
}

/// The name of a constant or a function, in lowercase.
fn read_name(chars: &mut Peekable<Chars<'_>>) -> String {
    take_while(chars, |character| character.is_ascii_alphanumeric()).to_ascii_lowercase()
}

/// Takes characters for as long as they belong.
fn take_while(chars: &mut Peekable<Chars<'_>>, belongs: impl Fn(char) -> bool) -> String {
    let mut taken = String::new();
    while let Some(character) = chars.next_if(|character| belongs(*character)) {
        taken.push(character);
    }
    taken
}

/// The token of a single sign. The typographic times and divide signs are read as * and /.
fn sign(character: char) -> Result<Token, String> {
    match character {
        '+' | '-' | '*' | '/' | '%' | '^' => Ok(Token::Op(character)),
        '\u{d7}' => Ok(Token::Op('*')),
        '\u{f7}' => Ok(Token::Op('/')),
        '(' => Ok(Token::Open),
        ')' => Ok(Token::Close),
        ',' => Ok(Token::Comma),
        other => Err(format!("{other} is not part of arithmetic")),
    }
}
