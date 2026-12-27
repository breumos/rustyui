//! `f!`: finds the expressions between braces and hands them to `format!`.

use proc_macro2::TokenStream;
use quote::quote;
use std::{iter::Peekable, str::Chars};
use syn::{Error, Expr, LitStr, Result, parse::ParseStream, parse::Parser};

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let literal = parse_literal.parse2(input)?;
    let at_literal = |message: String| Error::new(literal.span(), message);

    let template = Template::parse(&literal.value()).map_err(|m| at_literal(m.to_string()))?;
    let values = template
        .values
        .iter()
        .map(|source| {
            LitStr::new(source, literal.span())
                .parse::<Expr>()
                .map_err(|error| at_literal(format!("`{source}` is not valid Rust: {error}")))
        })
        .collect::<Result<Vec<_>>>()?;
    let format = LitStr::new(&template.format, literal.span());
    Ok(quote!(::std::format!(#format, #(#values),*)))
}

fn parse_literal(input: ParseStream) -> Result<LitStr> {
    let literal: LitStr = input.parse().map_err(|error| {
        Error::new(
            error.span(),
            "f! takes one text in quotes, such as f!(\"Hi {name}\")",
        )
    })?;
    if input.is_empty() {
        Ok(literal)
    } else {
        Err(input.error("the text ended early. To use quotes inside it, write f!(r#\"...\"#)"))
    }
}

/// `"Hi {user.name}, {price:.2}"` as the format text `"Hi {0}, {1:.2}"` and its two values.
#[derive(Default)]
struct Template {
    format: String,
    values: Vec<String>,
}

impl Template {
    fn parse(source: &str) -> std::result::Result<Self, &'static str> {
        let mut template = Self::default();
        let mut rest = source.chars().peekable();
        while let Some(letter) = rest.next() {
            match letter {
                '{' | '}' if rest.next_if_eq(&letter).is_some() => {
                    template.format.extend([letter, letter]);
                }
                '}' => return Err("this `}` has no matching `{`. Write `}}` to show a brace"),
                '{' => template.add(Placeholder::parse(&mut rest)?),
                _ => template.format.push(letter),
            }
        }
        Ok(template)
    }

    fn add(&mut self, placeholder: Placeholder) {
        let index = self.values.len();
        let spec = placeholder.spec.map(|spec| format!(":{spec}"));
        self.format
            .push_str(&format!("{{{index}{}}}", spec.unwrap_or_default()));
        self.values.push(placeholder.value);
    }
}

/// What stands between `{` and `}`.
struct Placeholder {
    value: String,
    /// The part after a single colon, such as `.2` in `{price:.2}`.
    spec: Option<String>,
}

impl Placeholder {
    /// Reads up to the closing brace. Braces and colons inside brackets, quotes and paths belong
    /// to the expression.
    fn parse(rest: &mut Peekable<Chars>) -> std::result::Result<Self, &'static str> {
        const UNCLOSED: &str = "this `{` is never closed. Write `{{` to show a brace";
        let mut value = String::new();
        let mut depth = 0;
        let spec = loop {
            let letter = rest.next().ok_or(UNCLOSED)?;
            match letter {
                '}' if depth == 0 => break None,
                ':' if depth == 0 => {
                    if rest.next_if_eq(&':').is_some() {
                        value.push_str("::");
                        continue;
                    }
                    let mut spec = String::new();
                    loop {
                        match rest.next().ok_or(UNCLOSED)? {
                            '}' => break,
                            letter => spec.push(letter),
                        }
                    }
                    break Some(spec);
                }
                '"' => {
                    value.push(letter);
                    copy_text(rest, &mut value).ok_or(UNCLOSED)?;
                }
                '\'' => {
                    value.push(letter);
                    copy_character(rest, &mut value);
                }
                _ => {
                    match letter {
                        '(' | '[' | '{' => depth += 1,
                        ')' | ']' | '}' => depth -= 1,
                        _ => {}
                    }
                    value.push(letter);
                }
            }
        };
        if value.trim().is_empty() {
            return Err(
                "put a value between the braces, such as `{name}`. Write `{{}}` to show braces",
            );
        }
        Ok(Self { value, spec })
    }
}

/// Copies the rest of a quoted text, up to and including the closing quote.
fn copy_text(rest: &mut Peekable<Chars>, into: &mut String) -> Option<()> {
    loop {
        let letter = rest.next()?;
        into.push(letter);
        match letter {
            '\\' => into.push(rest.next()?),
            '"' => return Some(()),
            _ => {}
        }
    }
}

/// Copies the rest of a quoted character such as `'}'`, `'\n'` or `'\u{7d}'`. A lifetime has no
/// closing quote, so nothing is copied for it.
fn copy_character(rest: &mut Peekable<Chars>, into: &mut String) {
    let mut ahead = rest.clone();
    match (ahead.next(), ahead.next()) {
        (Some('\\'), _) => {
            // Whatever follows the backslash belongs to the escape, even a quote: `'\''`. The rest
            // of it (`u{7d}`, `x7d`) holds no quote, so the next quote closes the character.
            into.extend(rest.take(2));
            for letter in rest.by_ref() {
                into.push(letter);
                if letter == '\'' {
                    break;
                }
            }
        }
        (_, Some('\'')) => into.extend(rest.take(2)),
        _ => {}
    }
}
