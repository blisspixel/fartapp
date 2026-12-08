//! Shared grammar checks; each protocol selects its own allocation limits.

use std::fmt;

use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

use crate::Diagnostic;

#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub nodes: usize,
    pub array: usize,
    pub journal: usize,
}

impl Limits {
    pub const RESERVOIR: Self = Self {
        nodes: 8192,
        array: 512,
        journal: 512,
    };
    pub const COMMAND: Self = Self {
        nodes: 4096,
        array: 64,
        journal: 17,
    };
    pub const TRANSCRIPT: Self = Self {
        nodes: 65_536,
        array: 64,
        journal: 17,
    };
}

enum PathSegment {
    Key(String),
    Index(usize),
}

fn format_pointer(segments: &[PathSegment]) -> String {
    if segments.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for seg in segments {
        out.push('/');
        match seg {
            PathSegment::Key(key) => {
                for ch in key.chars() {
                    match ch {
                        '~' => out.push_str("~0"),
                        '/' => out.push_str("~1"),
                        _ => out.push(ch),
                    }
                }
            }
            PathSegment::Index(idx) => {
                use std::fmt::Write as _;
                let _ = write!(out, "{idx}");
            }
        }
    }
    out
}

pub(crate) fn document(data: &[u8], limits: Limits) -> Result<Value, Diagnostic> {
    if data.iter().all(|byte| b" \t\r\n".contains(byte)) {
        return Err(Diagnostic::new("syntax", "/", "empty_input"));
    }
    let mut issue = None;
    let mut remaining = limits.nodes;
    let mut path_stack = Vec::with_capacity(16);
    let mut decoder = serde_json::Deserializer::from_slice(data);
    let parsed = StrictValue {
        depth: 0,
        path_stack: &mut path_stack,
        issue: &mut issue,
        remaining: &mut remaining,
        limits,
        allowed: true,
    }
    .deserialize(&mut decoder);
    let value = parsed
        .map_err(|_| issue.unwrap_or_else(|| Diagnostic::new("syntax", "/", "malformed_json")))?;
    decoder
        .end()
        .map_err(|_| Diagnostic::new("syntax", "/", "trailing_json_value"))?;
    Ok(value)
}

struct StrictValue<'a> {
    depth: usize,
    path_stack: &'a mut Vec<PathSegment>,
    issue: &'a mut Option<Diagnostic>,
    remaining: &'a mut usize,
    limits: Limits,
    allowed: bool,
}

impl StrictValue<'_> {
    fn refuse<E: de::Error>(&mut self, reason: &'static str) -> E {
        let path = format_pointer(self.path_stack);
        *self.issue = Some(Diagnostic::new("syntax", &path, reason));
        E::custom(reason)
    }

    fn is_journal_root(&self) -> bool {
        matches!(
            self.path_stack.as_slice(),
            [PathSegment::Key(k)] if k == "journal"
        )
    }
}

impl<'de> DeserializeSeed<'de> for StrictValue<'_> {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(mut self, deserializer: D) -> Result<Value, D::Error> {
        if !self.allowed {
            return Err(self.refuse("collection_limit_exceeded"));
        }
        if self.depth > 32 {
            return Err(self.refuse("maximum_depth_exceeded"));
        }
        if *self.remaining == 0 {
            return Err(self.refuse("node_limit_exceeded"));
        }
        *self.remaining -= 1;
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for StrictValue<'_> {
    type Value = Value;
    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("bounded JSON without duplicate members")
    }
    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }
    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_f64<E: de::Error>(mut self, value: f64) -> Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| self.refuse("malformed_json"))
    }
    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }
    fn visit_string<E: de::Error>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        let limit = if self.is_journal_root() {
            self.limits.journal
        } else {
            self.limits.array
        };
        // The seed refuses the first excess element before its value is decoded.
        loop {
            let idx = values.len();
            self.path_stack.push(PathSegment::Index(idx));
            let next = sequence.next_element_seed(StrictValue {
                depth: self.depth + 1,
                path_stack: &mut *self.path_stack,
                issue: &mut *self.issue,
                remaining: &mut *self.remaining,
                limits: self.limits,
                allowed: idx < limit,
            });
            self.path_stack.pop();
            match next? {
                Some(value) => values.push(value),
                None => break,
            }
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(mut self, mut access: A) -> Result<Value, A::Error> {
        let mut values = Map::new();
        while let Some(key) = access.next_key::<String>()? {
            if key.len() > 128 {
                return Err(self.refuse("member_name_too_long"));
            }
            self.path_stack.push(PathSegment::Key(key.clone()));
            if values.contains_key(&key) {
                let path = format_pointer(self.path_stack);
                self.path_stack.pop();
                *self.issue = Some(Diagnostic::new("syntax", &path, "duplicate_member"));
                return Err(de::Error::custom("duplicate_member"));
            }
            let next = access.next_value_seed(StrictValue {
                depth: self.depth + 1,
                path_stack: &mut *self.path_stack,
                issue: &mut *self.issue,
                remaining: &mut *self.remaining,
                limits: self.limits,
                allowed: true,
            });
            self.path_stack.pop();
            values.insert(key, next?);
        }
        Ok(Value::Object(values))
    }
}
