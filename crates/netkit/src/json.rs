//! A small JSON reader and writer.
//!
//! Deliberate limits, matching the project rules:
//! - Numbers are integers only (`i64`). A fraction or exponent is a parse
//!   error, so no floating point can sneak into money or quantities.
//! - Objects keep their keys in the order they were read or built, so
//!   writing is deterministic.

use std::fmt;

/// Maximum nesting of arrays and objects accepted by the reader.
pub const MAX_DEPTH: usize = 64;

/// A JSON value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Array(Vec<Json>),
    /// Key/value pairs in insertion order.
    Object(Vec<(String, Json)>),
}

/// A parse error with a 1-based line and column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for JsonError {}

impl Json {
    /// Parses a complete JSON document.
    pub fn parse(text: &str) -> Result<Json, JsonError> {
        let mut p = Parser {
            src: text.as_bytes(),
            pos: 0,
        };
        p.skip_ws();
        let value = p.value(0)?;
        p.skip_ws();
        if p.pos != p.src.len() {
            return Err(p.err("unexpected text after the JSON value"));
        }
        Ok(value)
    }

    /// Looks up a key in an object. `None` for other kinds of value.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    /// Appends the compact text form of this value to `out`.
    pub fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::Int(n) => out.push_str(&n.to_string()),
            Json::Str(s) => write_string(s, out),
            Json::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Object(pairs) => {
                out.push('{');
                for (i, (key, value)) in pairs.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_string(key, out);
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// Compact text form, with no extra whitespace.
impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        self.write(&mut out);
        f.write_str(&out)
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn err(&self, message: &str) -> JsonError {
        let before = &self.src[..self.pos.min(self.src.len())];
        let line = 1 + before.iter().filter(|&&b| b == b'\n').count();
        let line_start = before
            .iter()
            .rposition(|&b| b == b'\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        // Column counts characters, not bytes: skip UTF-8 continuation bytes.
        let column = 1 + before[line_start..]
            .iter()
            .filter(|&&b| (b & 0xC0) != 0x80)
            .count();
        JsonError {
            line,
            column,
            message: message.to_string(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        if depth > MAX_DEPTH {
            return Err(self.err("nesting is too deep"));
        }
        match self.peek() {
            None => Err(self.err("unexpected end of input")),
            Some(b'n') => self.literal("null", Json::Null),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'"') => self.string().map(Json::Str),
            Some(b'[') => self.array(depth),
            Some(b'{') => self.object(depth),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(self.err("unexpected character")),
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, JsonError> {
        if self.src[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(self.err("unexpected character"))
        }
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        let digits = &self.src[digits_start..self.pos];
        if digits.is_empty() {
            return Err(self.err("expected a digit"));
        }
        if digits.len() > 1 && digits[0] == b'0' {
            self.pos = digits_start;
            return Err(self.err("numbers may not have leading zeros"));
        }
        if let Some(b'.' | b'e' | b'E') = self.peek() {
            return Err(self.err("only integer numbers are supported"));
        }
        let text = std::str::from_utf8(&self.src[start..self.pos]).expect("ASCII digits");
        match text.parse::<i64>() {
            Ok(n) => Ok(Json::Int(n)),
            Err(_) => {
                self.pos = start;
                Err(self.err("number does not fit in 64 bits"))
            }
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        // Caller guarantees the opening quote.
        self.pos += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.err("unterminated string")),
                Some(b'"') => {
                    self.pos += 1;
                    break;
                }
                Some(b'\\') => {
                    self.pos += 1;
                    let c = self.escape()?;
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                }
                Some(b) if b < 0x20 => {
                    return Err(self.err("control character inside a string"));
                }
                Some(b) => {
                    out.push(b);
                    self.pos += 1;
                }
            }
        }
        // The input was a &str and only whole bytes were copied, so this
        // cannot fail; keep it as an error rather than a panic anyway.
        String::from_utf8(out).map_err(|_| self.err("invalid UTF-8 in string"))
    }

    fn escape(&mut self) -> Result<char, JsonError> {
        let b = match self.peek() {
            Some(b) => b,
            None => return Err(self.err("unterminated string")),
        };
        let c = match b {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{08}',
            b'f' => '\u{0C}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                self.pos += 1;
                return self.unicode_escape();
            }
            _ => return Err(self.err("unknown escape sequence")),
        };
        self.pos += 1;
        Ok(c)
    }

    /// Reads the part of a `\uXXXX` escape after the `u`, joining a
    /// surrogate pair if there is one.
    fn unicode_escape(&mut self) -> Result<char, JsonError> {
        let first = self.hex4()?;
        let code = if (0xD800..0xDC00).contains(&first) {
            if !self.src[self.pos..].starts_with(b"\\u") {
                return Err(self.err("high surrogate without a low surrogate"));
            }
            self.pos += 2;
            let second = self.hex4()?;
            if !(0xDC00..0xE000).contains(&second) {
                return Err(self.err("high surrogate without a low surrogate"));
            }
            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else {
            first
        };
        char::from_u32(code).ok_or_else(|| self.err("invalid unicode escape"))
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit = match self.peek() {
                Some(b @ b'0'..=b'9') => (b - b'0') as u32,
                Some(b @ b'a'..=b'f') => (b - b'a') as u32 + 10,
                Some(b @ b'A'..=b'F') => (b - b'A') as u32 + 10,
                _ => return Err(self.err("expected four hex digits")),
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    fn array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(self.err("expected ',' or ']'")),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.pos += 1;
        let mut pairs: Vec<(String, Json)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(pairs));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("expected a string key"));
            }
            let key_pos = self.pos;
            let key = self.string()?;
            if pairs.iter().any(|(k, _)| *k == key) {
                self.pos = key_pos;
                return Err(self.err("duplicate key in object"));
            }
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err("expected ':'"));
            }
            self.pos += 1;
            self.skip_ws();
            let value = self.value(depth + 1)?;
            pairs.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(pairs));
                }
                _ => return Err(self.err("expected ',' or '}'")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: &[(&str, Json)]) -> Json {
        Json::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    }

    #[test]
    fn parses_scalars() {
        assert_eq!(Json::parse("null"), Ok(Json::Null));
        assert_eq!(Json::parse(" true "), Ok(Json::Bool(true)));
        assert_eq!(Json::parse("false"), Ok(Json::Bool(false)));
        assert_eq!(Json::parse("0"), Ok(Json::Int(0)));
        assert_eq!(Json::parse("-42"), Ok(Json::Int(-42)));
        assert_eq!(
            Json::parse("9223372036854775807"),
            Ok(Json::Int(i64::MAX))
        );
        assert_eq!(
            Json::parse("-9223372036854775808"),
            Ok(Json::Int(i64::MIN))
        );
        assert_eq!(Json::parse("\"hi\""), Ok(Json::Str("hi".to_string())));
    }

    #[test]
    fn parses_nested_structures_in_order() {
        let text = r#"{ "b": [1, 2, {"c": null}], "a": "x" }"#;
        let expected = obj(&[
            (
                "b",
                Json::Array(vec![
                    Json::Int(1),
                    Json::Int(2),
                    obj(&[("c", Json::Null)]),
                ]),
            ),
            ("a", Json::Str("x".to_string())),
        ]);
        assert_eq!(Json::parse(text), Ok(expected));
    }

    #[test]
    fn parses_string_escapes() {
        let parsed = Json::parse(r#""a\"b\\c\/d\n\t\u00e9\ud83c\udf5c""#).unwrap();
        assert_eq!(parsed, Json::Str("a\"b\\c/d\n\t\u{e9}\u{1F35C}".to_string()));
    }

    #[test]
    fn keeps_non_ascii_text() {
        let parsed = Json::parse("\"feijão\"").unwrap();
        assert_eq!(parsed.as_str(), Some("feijão"));
    }

    #[test]
    fn rejects_non_integer_numbers() {
        for text in ["1.5", "1e3", "2E-1"] {
            let err = Json::parse(text).unwrap_err();
            assert_eq!(err.message, "only integer numbers are supported", "{text}");
        }
        assert!(Json::parse("01").is_err());
        assert!(Json::parse("-").is_err());
        assert!(Json::parse("9223372036854775808").is_err());
    }

    #[test]
    fn rejects_malformed_documents() {
        for text in [
            "",
            "nul",
            "[1,",
            "[1 2]",
            "[1,]",
            "{\"a\" 1}",
            "{\"a\":1,}",
            "{a:1}",
            "\"open",
            "\"bad\\q\"",
            "\"\\ud83c\"",
            "\"line\nbreak\"",
            "1 2",
            "{\"a\":1,\"a\":2}",
        ] {
            assert!(Json::parse(text).is_err(), "should reject: {text:?}");
        }
    }

    #[test]
    fn rejects_excessive_nesting() {
        let deep = "[".repeat(MAX_DEPTH + 2) + &"]".repeat(MAX_DEPTH + 2);
        assert_eq!(Json::parse(&deep).unwrap_err().message, "nesting is too deep");
        let ok = "[".repeat(MAX_DEPTH) + &"]".repeat(MAX_DEPTH);
        assert!(Json::parse(&ok).is_ok());
    }

    #[test]
    fn reports_line_and_column() {
        let err = Json::parse("{\n  \"a\": 1,\n  \"b\": ?\n}").unwrap_err();
        assert_eq!((err.line, err.column), (3, 8));
        assert_eq!(err.to_string(), "3:8: unexpected character");

        // Columns count characters, not bytes.
        let err = Json::parse("[\"ção\", ?]").unwrap_err();
        assert_eq!((err.line, err.column), (1, 9));
    }

    #[test]
    fn writes_compact_text() {
        let value = obj(&[
            ("name", Json::Str("arroz \"branco\"\n".to_string())),
            ("price", Json::Int(1299)),
            ("tags", Json::Array(vec![Json::Bool(true), Json::Null])),
            ("empty", Json::Object(vec![])),
        ]);
        assert_eq!(
            value.to_string(),
            r#"{"name":"arroz \"branco\"\n","price":1299,"tags":[true,null],"empty":{}}"#
        );
    }

    #[test]
    fn writes_control_characters_as_escapes() {
        let value = Json::Str("a\u{01}b".to_string());
        assert_eq!(value.to_string(), "\"a\\u0001b\"");
    }

    #[test]
    fn write_then_parse_round_trips() {
        let value = obj(&[
            ("text", Json::Str("tab\t quote\" slash\\ é 🍜 \u{07}".to_string())),
            ("n", Json::Int(-7)),
            (
                "list",
                Json::Array(vec![Json::Int(i64::MIN), Json::Int(i64::MAX), Json::Array(vec![])]),
            ),
            ("nested", obj(&[("ok", Json::Bool(false))])),
        ]);
        let text = value.to_string();
        assert_eq!(Json::parse(&text), Ok(value.clone()));
        // And the text itself is stable.
        assert_eq!(Json::parse(&text).unwrap().to_string(), text);
    }

    #[test]
    fn accessors() {
        let value = Json::parse(r#"{"s":"x","n":3,"b":true,"a":[1]}"#).unwrap();
        assert_eq!(value.get("s").and_then(Json::as_str), Some("x"));
        assert_eq!(value.get("n").and_then(Json::as_i64), Some(3));
        assert_eq!(value.get("b").and_then(Json::as_bool), Some(true));
        assert_eq!(value.get("a").and_then(Json::as_array).map(|a| a.len()), Some(1));
        assert_eq!(value.get("missing"), None);
        assert_eq!(Json::Int(1).get("s"), None);
    }
}
