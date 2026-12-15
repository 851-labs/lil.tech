// JSON reader for bounded MCP frames. Retain only the types used by our
// protocol. Validate all other values, including ignored extension fields.
use std::collections::BTreeMap;

pub(super) type Object = BTreeMap<String, Value>;

#[derive(Debug)]
pub(super) enum Value {
    Object(Object),
    Text(String),
    Integer(String),
    Other,
}

impl Value {
    pub fn object(&self) -> Option<&Object> {
        match self {
            Self::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s),
            _ => None,
        }
    }
}

pub(super) fn parse(bytes: &[u8]) -> Option<Value> {
    let mut p = Parser(str::from_utf8(bytes).ok()?);
    let value = p.value(0)?;
    p.space();
    p.0.is_empty().then_some(value)
}

struct Parser<'a>(&'a str);

impl Parser<'_> {
    fn space(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\t', '\r', '\n']);
    }

    fn eat(&mut self, prefix: &str) -> bool {
        if let Some(rest) = self.0.strip_prefix(prefix) {
            self.0 = rest;
            true
        } else {
            false
        }
    }

    fn value(&mut self, depth: u8) -> Option<Value> {
        if depth > 32 {
            return None;
        }
        self.space();
        if self.eat("{") {
            let mut fields = Object::new();
            self.space();
            if !self.eat("}") {
                loop {
                    self.space();
                    let key = self.string()?;
                    self.space();
                    if !self.eat(":") || fields.insert(key, self.value(depth + 1)?).is_some() {
                        return None;
                    }
                    self.space();
                    if self.eat("}") {
                        break;
                    }
                    self.eat(",").then_some(())?;
                }
            }
            Some(Value::Object(fields))
        } else if self.eat("[") {
            self.space();
            if !self.eat("]") {
                loop {
                    self.value(depth + 1)?;
                    self.space();
                    if self.eat("]") {
                        break;
                    }
                    self.eat(",").then_some(())?;
                }
            }
            Some(Value::Other)
        } else if self.0.starts_with('"') {
            self.string().map(Value::Text)
        } else if self.eat("true") || self.eat("false") || self.eat("null") {
            Some(Value::Other)
        } else {
            self.number()
        }
    }

    fn number(&mut self) -> Option<Value> {
        let start = self.0;
        self.eat("-");
        if !self.eat("0") {
            self.digits()?;
        }
        let fraction = self.eat(".");
        if fraction {
            self.digits()?;
        }
        let exponent = self.eat("e") || self.eat("E");
        if exponent {
            if !self.eat("-") {
                self.eat("+");
            }
            self.digits()?;
        }
        Some(if fraction || exponent {
            Value::Other
        } else {
            Value::Integer(start[..start.len() - self.0.len()].into())
        })
    }

    fn digits(&mut self) -> Option<()> {
        let before = self.0.len();
        self.0 = self.0.trim_start_matches(|c: char| c.is_ascii_digit());
        (before > self.0.len()).then_some(())
    }

    fn next(&mut self) -> Option<char> {
        let c = self.0.chars().next()?;
        self.0 = &self.0[c.len_utf8()..];
        Some(c)
    }

    fn string(&mut self) -> Option<String> {
        self.eat("\"").then_some(())?;
        let mut text = String::new();
        loop {
            text.push(match self.next()? {
                '"' => return Some(text),
                '\0'..='\x1f' => return None,
                '\\' => match self.next()? {
                    c @ ('\\' | '"' | '/') => c,
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'b' => '\x08',
                    'f' => '\x0c',
                    'u' => self.unicode()?,
                    _ => return None,
                },
                c => c,
            });
        }
    }

    fn hex_quad(&mut self) -> Option<u32> {
        (0..4).try_fold(0u32, |n, _| Some(n * 16 + self.next()?.to_digit(16)?))
    }

    fn unicode(&mut self) -> Option<char> {
        let high = self.hex_quad()?;
        if !(0xd800..=0xdbff).contains(&high) {
            return char::from_u32(high);
        }
        self.eat("\\u").then_some(())?;
        let low = self.hex_quad()?;
        (0xdc00..=0xdfff).contains(&low).then_some(())?;
        char::from_u32(0x10000 + ((high - 0xd800) << 10) + low - 0xdc00)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_ignored_values_duplicate_keys_and_deep_nesting() {
        for bad in [
            "",
            "[,]",
            "[1,]",
            "[1 2]",
            "[[]",
            "00",
            "-.",
            "+1",
            "1.",
            ".1",
            "1e+",
            "1e-+2",
            "true false",
            r#"{"a":null,}"#,
            r#"{"a":1,"\u0061":2}"#,
            r#""\q""#,
            r#""\u+000""#,
            r#""\ud800""#,
            r#""\udc00""#,
            r#""\ud800\u0041""#,
            "\"\0\"",
            &format!("{}0{}", "[".repeat(8000), "]".repeat(8000)),
        ] {
            assert!(parse(bad.as_bytes()).is_none(), "{bad}");
        }
        assert!(parse(b"[ true, false, null, {}, [1, 0e+3, -0.1E-9] ]").is_some());
        let value = parse(br#""\/\n\t\b\f\r\u0000\uD83D\uDE00""#).unwrap();
        assert_eq!(value.text(), Some("/\n\t\x08\x0c\r\0😀"));
    }
}
