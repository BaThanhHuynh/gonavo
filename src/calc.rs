use crate::i18n::{Language, strings};
use crate::launcher::{Candidate, Kind};
use std::ffi::OsString;

#[derive(Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    LParen,
    RParen,
}

fn looks_like_date(text: &str) -> bool {
    if text.contains(char::is_whitespace) {
        return false;
    }
    for sep in ['-', '/'] {
        let parts: Vec<&str> = text.split(sep).collect();
        if parts.len() == 3
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        {
            let lengths = [parts[0].len(), parts[1].len(), parts[2].len()];
            if (lengths[0] == 4 && lengths[1] <= 2 && lengths[2] <= 2)
                || (lengths[2] == 4 && lengths[0] <= 2 && lengths[1] <= 2)
            {
                return true;
            }
        }
    }
    false
}

fn tokenize(input: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = input.chars().collect();
    let mut index = 0;
    let mut tokens = Vec::new();
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        match ch {
            '+' => {
                tokens.push(Token::Plus);
                index += 1;
            }
            '-' | '\u{2212}' => {
                tokens.push(Token::Minus);
                index += 1;
            }
            '*' => {
                if chars.get(index + 1) == Some(&'*') {
                    tokens.push(Token::Caret);
                    index += 2;
                } else {
                    tokens.push(Token::Star);
                    index += 1;
                }
            }
            '\u{00D7}' => {
                tokens.push(Token::Star);
                index += 1;
            }
            '/' | '\u{00F7}' => {
                tokens.push(Token::Slash);
                index += 1;
            }
            '%' => {
                tokens.push(Token::Percent);
                index += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                index += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                index += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                index += 1;
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = index;
                let mut dot = false;
                let mut digits = 0usize;
                while index < chars.len() {
                    let next = chars[index];
                    if next.is_ascii_digit() {
                        digits += 1;
                        index += 1;
                    } else if next == '.' && !dot {
                        dot = true;
                        index += 1;
                    } else {
                        break;
                    }
                }
                if digits == 0 {
                    return None;
                }
                let slice: String = chars[start..index].iter().collect();
                let value = slice.parse::<f64>().ok()?;
                tokens.push(Token::Number(value));
            }
            c if c.is_ascii_alphabetic() => {
                let start = index;
                while index < chars.len() && chars[index].is_ascii_alphabetic() {
                    index += 1;
                }
                let word: String = chars[start..index]
                    .iter()
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                tokens.push(Token::Ident(word));
            }
            _ => return None,
        }
    }
    Some(tokens)
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
    has_op: bool,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            position: 0,
            has_op: false,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn peek_next(&self) -> Option<&Token> {
        self.tokens.get(self.position + 1)
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut value = self.parse_term()?;
        while let Some(token) = self.peek() {
            match token {
                Token::Plus => {
                    self.position += 1;
                    self.has_op = true;
                    value += self.parse_term()?;
                }
                Token::Minus => {
                    self.position += 1;
                    self.has_op = true;
                    value -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Some(value)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut value = self.parse_unary()?;
        while let Some(token) = self.peek() {
            match token {
                Token::Star => {
                    self.position += 1;
                    self.has_op = true;
                    value *= self.parse_unary()?;
                }
                Token::Slash => {
                    self.position += 1;
                    self.has_op = true;
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return None;
                    }
                    value /= rhs;
                }
                Token::Percent => {
                    self.position += 1;
                    self.has_op = true;
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return None;
                    }
                    value %= rhs;
                }
                _ => break,
            }
        }
        Some(value)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_postfix()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.position += 1;
            self.has_op = true;
            // Parse a signed exponent without making chained powers left-associative.
            let exponent = self.parse_unary()?;
            Some(base.powf(exponent))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Token::Plus) => {
                self.position += 1;
                self.parse_unary()
            }
            Some(Token::Minus) => {
                self.position += 1;
                Some(-self.parse_unary()?)
            }
            _ => self.parse_power(),
        }
    }

    fn parse_postfix(&mut self) -> Option<f64> {
        let mut value = self.parse_primary()?;
        while matches!(self.peek(), Some(Token::Percent))
            && !matches!(
                self.peek_next(),
                Some(Token::Number(_) | Token::Ident(_) | Token::LParen)
            )
        {
            self.position += 1;
            self.has_op = true;
            value /= 100.0;
        }
        Some(value)
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.peek()?.clone() {
            Token::Number(value) => {
                self.position += 1;
                Some(value)
            }
            Token::LParen => {
                self.position += 1;
                let value = self.parse_expr()?;
                if !matches!(self.peek(), Some(Token::RParen)) {
                    return None;
                }
                self.position += 1;
                Some(value)
            }
            Token::Ident(name) => {
                self.position += 1;
                if name == "pi" && !matches!(self.peek(), Some(Token::LParen)) {
                    return Some(std::f64::consts::PI);
                }
                if !matches!(self.peek(), Some(Token::LParen)) {
                    return None;
                }
                self.position += 1;
                let arg = self.parse_expr()?;
                if !matches!(self.peek(), Some(Token::RParen)) {
                    return None;
                }
                self.position += 1;
                self.has_op = true;
                match name.as_str() {
                    "sqrt" if arg >= 0.0 => Some(arg.sqrt()),
                    "abs" => Some(arg.abs()),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

fn format_number(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let abs = value.abs();
    if abs < 1e-12 {
        return Some("0".to_owned());
    }
    if (1e-9..1e15).contains(&abs) {
        let mut text = format!("{value:.10}");
        if text.contains('.') {
            while text.ends_with('0') {
                text.pop();
            }
            if text.ends_with('.') {
                text.pop();
            }
        }
        if text == "-0" {
            return Some("0".to_owned());
        }
        Some(text)
    } else {
        Some(format!("{value:e}"))
    }
}

fn format_converted(value: f64, suffix: &str) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let rounded = (value * 10_000.0).round() / 10_000.0;
    let num = format_number(rounded)?;
    Some(format!("{num} {suffix}"))
}

fn parse_int_literal(raw: &str) -> Option<u64> {
    let clean = raw.trim().replace('_', "");
    if let Some(hex) = clean
        .strip_prefix("0x")
        .or_else(|| clean.strip_prefix("0X"))
    {
        (!hex.is_empty()).then(|| u64::from_str_radix(hex, 16).ok())?
    } else if let Some(bin) = clean
        .strip_prefix("0b")
        .or_else(|| clean.strip_prefix("0B"))
    {
        (!bin.is_empty()).then(|| u64::from_str_radix(bin, 2).ok())?
    } else if let Some(oct) = clean
        .strip_prefix("0o")
        .or_else(|| clean.strip_prefix("0O"))
    {
        (!oct.is_empty()).then(|| u64::from_str_radix(oct, 8).ok())?
    } else {
        clean.parse::<u64>().ok()
    }
}

fn eval_base(trimmed: &str) -> Option<String> {
    let lower = trimmed.to_ascii_lowercase();
    if (lower.starts_with("0x") || lower.starts_with("0b") || lower.starts_with("0o"))
        && !lower.contains(char::is_whitespace)
    {
        return parse_int_literal(&lower).map(|n| n.to_string());
    }
    let (lhs, rhs) = split_conversion(&lower)?;
    let value = parse_int_literal(lhs)?;
    match rhs {
        "hex" => Some(format!("0x{value:X}")),
        "bin" => Some(format!("0b{value:b}")),
        "oct" => Some(format!("0o{value:o}")),
        "dec" => Some(value.to_string()),
        _ => None,
    }
}

fn split_conversion(lower: &str) -> Option<(&str, &str)> {
    for sep in [" to ", " in ", " -> ", " => "] {
        if let Some((lhs, rhs)) = lower.split_once(sep) {
            let lhs = lhs.trim();
            let rhs = rhs.trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some((lhs, rhs));
            }
        }
    }
    None
}

fn split_number_unit(input: &str) -> Option<(f64, &str)> {
    let bytes = input.as_bytes();
    let mut end = 0usize;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    let mut dot = false;
    let mut digits = 0usize;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_digit() {
            digits += 1;
            end += 1;
        } else if b == b'.' && !dot {
            dot = true;
            end += 1;
        } else {
            break;
        }
    }
    if digits == 0 {
        return None;
    }
    let num = input[..end].parse::<f64>().ok()?;
    let unit = input[end..].trim();
    (!unit.is_empty()).then_some((num, unit))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dimension {
    Length,
    Weight,
    Data,
    Time,
}

fn linear_unit(raw: &str) -> Option<(Dimension, f64, &'static str)> {
    match raw {
        "mm" => Some((Dimension::Length, 0.001, "mm")),
        "cm" => Some((Dimension::Length, 0.01, "cm")),
        "m" | "meter" | "meters" => Some((Dimension::Length, 1.0, "m")),
        "km" => Some((Dimension::Length, 1000.0, "km")),
        "in" | "inch" | "inches" => Some((Dimension::Length, 0.0254, "in")),
        "ft" | "foot" | "feet" => Some((Dimension::Length, 0.3048, "ft")),
        "yd" | "yard" | "yards" => Some((Dimension::Length, 0.9144, "yd")),
        "mi" | "mile" | "miles" => Some((Dimension::Length, 1609.344, "mi")),
        "mg" => Some((Dimension::Weight, 0.001, "mg")),
        "g" | "gram" | "grams" => Some((Dimension::Weight, 1.0, "g")),
        "kg" => Some((Dimension::Weight, 1000.0, "kg")),
        "t" | "ton" | "tonne" => Some((Dimension::Weight, 1_000_000.0, "t")),
        "oz" => Some((Dimension::Weight, 28.349_523_125, "oz")),
        "lb" | "lbs" => Some((Dimension::Weight, 453.592_37, "lb")),
        "b" | "byte" | "bytes" => Some((Dimension::Data, 1.0, "B")),
        "kb" => Some((Dimension::Data, 1024.0, "KB")),
        "mb" => Some((Dimension::Data, 1_048_576.0, "MB")),
        "gb" => Some((Dimension::Data, 1_073_741_824.0, "GB")),
        "tb" => Some((Dimension::Data, 1_099_511_627_776.0, "TB")),
        "ms" => Some((Dimension::Time, 0.001, "ms")),
        "s" | "sec" | "secs" => Some((Dimension::Time, 1.0, "s")),
        "min" | "mins" => Some((Dimension::Time, 60.0, "min")),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some((Dimension::Time, 3600.0, "h")),
        "d" | "day" | "days" => Some((Dimension::Time, 86_400.0, "d")),
        "w" | "wk" | "week" | "weeks" => Some((Dimension::Time, 604_800.0, "w")),
        _ => None,
    }
}

fn temp_unit(raw: &str) -> Option<(char, &'static str)> {
    match raw {
        "c" | "°c" | "celsius" => Some(('c', "°C")),
        "f" | "°f" | "fahrenheit" => Some(('f', "°F")),
        "k" | "kelvin" => Some(('k', "K")),
        _ => None,
    }
}

fn eval_conversion(trimmed: &str) -> Option<String> {
    let lower = trimmed.to_ascii_lowercase();
    let (lhs, rhs) = split_conversion(&lower)?;
    let (value, from_raw) = split_number_unit(lhs)?;
    if let (Some((from_t, _)), Some((to_t, to_label))) = (temp_unit(from_raw), temp_unit(rhs)) {
        let celsius = match from_t {
            'c' => value,
            'f' => (value - 32.0) * 5.0 / 9.0,
            'k' => value - 273.15,
            _ => return None,
        };
        let converted = match to_t {
            'c' => celsius,
            'f' => celsius * 9.0 / 5.0 + 32.0,
            'k' => celsius + 273.15,
            _ => return None,
        };
        return format_converted(converted, to_label);
    }
    let (from_dim, from_scale, _) = linear_unit(from_raw)?;
    let (to_dim, to_scale, to_label) = linear_unit(rhs)?;
    if from_dim != to_dim {
        return None;
    }
    format_converted(value * from_scale / to_scale, to_label)
}

pub fn evaluate(query: &str) -> Option<String> {
    let trimmed = query.trim();
    let trimmed = trimmed
        .strip_prefix('=')
        .or_else(|| trimmed.strip_suffix('='))
        .unwrap_or(trimmed)
        .trim();
    if trimmed.is_empty() || looks_like_date(trimmed) {
        return None;
    }
    if let Some(base) = eval_base(trimmed) {
        return Some(base);
    }
    if let Some(converted) = eval_conversion(trimmed) {
        return Some(converted);
    }
    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return None;
    }
    let mut parser = Parser::new(&tokens);
    let value = parser.parse_expr()?;
    if parser.position != tokens.len() || !parser.has_op {
        return None;
    }
    format_number(value)
}

pub fn candidate(query: &str, lang: Language) -> Option<Candidate> {
    let answer = evaluate(query)?;
    Some(Candidate {
        name: format!("= {answer}"),
        detail: strings(lang).calc_detail.to_owned(),
        kind: Kind::Calc,
        target: OsString::from(answer),
        shell_item: None,
        keywords: "",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_arithmetic_precedence_percentages_and_functions() {
        assert_eq!(evaluate("12+34").as_deref(), Some("46"));
        assert_eq!(evaluate("12 + 34 =").as_deref(), Some("46"));
        assert_eq!(evaluate("= (2 + 3) * 4").as_deref(), Some("20"));
        assert_eq!(evaluate("0.1 + 0.2").as_deref(), Some("0.3"));
        assert_eq!(evaluate("10 / 4").as_deref(), Some("2.5"));
        assert_eq!(evaluate("2 ^ 10").as_deref(), Some("1024"));
        assert_eq!(evaluate("2 ** 3 ** 2").as_deref(), Some("512"));
        assert_eq!(evaluate("200 * 15%").as_deref(), Some("30"));
        assert_eq!(evaluate("15% * 200").as_deref(), Some("30"));
        assert_eq!(evaluate("17 % 5").as_deref(), Some("2"));
        assert_eq!(evaluate("sqrt(144)").as_deref(), Some("12"));
        assert_eq!(evaluate("abs(-42.5)").as_deref(), Some("42.5"));
        assert_eq!(evaluate("2026 - 12 - 5").as_deref(), Some("2009"));
    }

    #[test]
    fn exponentiation_binds_tighter_than_unary_signs() {
        assert_eq!(evaluate("-2^2").as_deref(), Some("-4"));
        assert_eq!(evaluate("(-2)^2").as_deref(), Some("4"));
        assert_eq!(evaluate("2^-2").as_deref(), Some("0.25"));
        assert_eq!(evaluate("2^-2^2").as_deref(), Some("0.0625"));
        assert_eq!(evaluate("2 * -3 ** 2").as_deref(), Some("-18"));
    }

    #[test]
    fn converts_units_temperatures_and_number_bases() {
        assert_eq!(evaluate("2.5 gb to mb").as_deref(), Some("2560 MB"));
        assert_eq!(evaluate("1024mb in gb").as_deref(), Some("1 GB"));
        assert_eq!(evaluate("37 c to f").as_deref(), Some("98.6 °F"));
        assert_eq!(evaluate("212 f to c").as_deref(), Some("100 °C"));
        assert_eq!(evaluate("10 km to mi").as_deref(), Some("6.2137 mi"));
        assert_eq!(evaluate("70 kg to lb").as_deref(), Some("154.3236 lb"));
        assert_eq!(evaluate("3.5 h to min").as_deref(), Some("210 min"));
        assert_eq!(evaluate("0xff").as_deref(), Some("255"));
        assert_eq!(evaluate("0b101010").as_deref(), Some("42"));
        assert_eq!(evaluate("255 to hex").as_deref(), Some("0xFF"));
        assert_eq!(evaluate("42 to bin").as_deref(), Some("0b101010"));
        assert_eq!(evaluate("10 kg to km"), None);
    }

    #[test]
    fn rejects_plain_numbers_dates_invalid_expressions_and_division_by_zero() {
        assert_eq!(evaluate("2026"), None);
        assert_eq!(evaluate("-5"), None);
        assert_eq!(evaluate("2026-12-05"), None);
        assert_eq!(evaluate("05/12/2026"), None);
        assert_eq!(evaluate("1080x1920"), None);
        assert_eq!(evaluate("1 / 0"), None);
        assert_eq!(evaluate("sqrt(-1)"), None);
        assert_eq!(evaluate("pi"), None);
        assert_eq!(evaluate("bao cao"), None);
    }
}
