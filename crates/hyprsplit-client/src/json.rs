use crate::types::ClientError;
use std::collections::BTreeMap;

const LBRACE: u8 = 0x7b;
const RBRACE: u8 = 0x7d;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Num(i64),
    Str(String),
    Arr(Vec<Value>),
    Obj(BTreeMap<String, Value>),
}

pub(crate) struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    pub(crate) fn parse_value(&mut self) -> Result<Value, ClientError> {
        match self.peek() {
            Some(LBRACE) => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(Value::Str),
            Some(b't') => self.expect_lit(b"true", Value::Bool(true)),
            Some(b'f') => self.expect_lit(b"false", Value::Bool(false)),
            Some(b'n') => self.expect_lit(b"null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(Value::Num),
            other => Err(ClientError::Parse(format!("unexpected token: {other:?}"))),
        }
    }

    fn expect_lit(&mut self, lit: &[u8], val: Value) -> Result<Value, ClientError> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(ClientError::Parse("invalid literal".to_string()))
        }
    }

    fn parse_object(&mut self) -> Result<Value, ClientError> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        if self.peek() == Some(RBRACE) {
            self.pos += 1;
            return Ok(Value::Obj(map));
        }
        loop {
            let key = self.parse_string()?;
            self.expect_byte(b':')?;
            let val = self.parse_value()?;
            map.insert(key, val);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(RBRACE) => {
                    self.pos += 1;
                    return Ok(Value::Obj(map));
                }
                _ => return Err(ClientError::Parse("expected comma or object end".into())),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Value, ClientError> {
        self.pos += 1;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Arr(items));
        }
        loop {
            items.push(self.parse_value()?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Arr(items));
                }
                _ => return Err(ClientError::Parse("expected comma or array end".into())),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, ClientError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => out.push(self.parse_escape()?),
                other => out.push(other as char),
            }
        }
        Err(ClientError::Parse("unterminated string".to_string()))
    }

    fn parse_escape(&mut self) -> Result<char, ClientError> {
        let Some(&esc) = self.bytes.get(self.pos) else {
            return Err(ClientError::Parse("incomplete escape".to_string()));
        };
        self.pos += 1;
        match esc {
            b'"' => Ok('"'),
            b'\\' => Ok('\\'),
            b'/' => Ok('/'),
            b'n' => Ok('\n'),
            b'r' => Ok('\r'),
            b't' => Ok('\t'),
            b'u' => self.parse_unicode_escape(),
            _ => Err(ClientError::Parse("invalid escape".to_string())),
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, ClientError> {
        let end = self.pos + 4;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| ClientError::Parse("short unicode escape".to_string()))?;
        let hex = std::str::from_utf8(slice)
            .map_err(|_| ClientError::Parse("bad unicode escape".to_string()))?;
        let code = u32::from_str_radix(hex, 16)
            .map_err(|_| ClientError::Parse("invalid hex escape".to_string()))?;
        self.pos = end;
        char::from_u32(code).ok_or_else(|| ClientError::Parse("invalid codepoint".to_string()))
    }

    fn parse_number(&mut self) -> Result<i64, ClientError> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| ClientError::Parse("invalid number bytes".to_string()))?;
        s.parse::<i64>()
            .map_err(|_| ClientError::Parse(format!("invalid integer: {s}")))
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), ClientError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(ClientError::Parse(format!(
                "expected '{}'",
                expected as char
            ))),
        }
    }
}
