//! Zero-overhead Serde deserialization helpers for request DTOs.
//!
//! Trims string fields in a single streaming deserialization pass without
//! intermediate `serde_json::Value` allocations or double-parsing.

use serde::{Deserialize, Deserializer};
use std::fmt;

struct TrimmedStringVisitor;

impl<'de> serde::de::Visitor<'de> for TrimmedStringVisitor {
    type Value = String;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(v.trim().to_owned())
    }

    fn visit_string<E: serde::de::Error>(self, mut v: String) -> Result<Self::Value, E> {
        trim_in_place(&mut v);
        Ok(v)
    }
}

struct TrimmedOptStringVisitor;

impl<'de> serde::de::Visitor<'de> for TrimmedOptStringVisitor {
    type Value = Option<String>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an optional string")
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        let trimmed = deserializer.deserialize_str(TrimmedStringVisitor)?;
        if trimmed.is_empty() {
            Ok(None)
        } else {
            Ok(Some(trimmed))
        }
    }
}

#[inline]
fn trim_in_place(s: &mut String) {
    let trimmed_end = s.trim_end().len();
    s.truncate(trimmed_end);
    let leading = s.len() - s.trim_start().len();
    if leading > 0 {
        s.drain(..leading);
    }
}

/// Deserializes a `String` while trimming leading and trailing whitespace in a single pass.
pub fn deserialize_trimmed<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_str(TrimmedStringVisitor)
}

/// Deserializes an `Option<String>`, trimming whitespace and converting empty strings to `None`.
pub fn deserialize_trimmed_opt<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_option(TrimmedOptStringVisitor)
}

/// Distinguishes between an omitted field (`None`) and an explicit `null` (`Some(None)`).
pub fn deserialize_nullable_field<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Sample {
        #[serde(deserialize_with = "deserialize_trimmed")]
        name: String,
        #[serde(default, deserialize_with = "deserialize_trimmed_opt")]
        code: Option<String>,
        #[serde(default, deserialize_with = "deserialize_nullable_field")]
        parent_id: Option<Option<u32>>,
    }

    #[test]
    fn trims_strings_and_normalizes_empty_optionals() {
        let parsed: Sample = serde_json::from_str(
            r#"{"name": "  Orbis School \n", "code": "   ", "parent_id": null}"#,
        )
        .unwrap();
        assert_eq!(parsed.name, "Orbis School");
        assert_eq!(parsed.code, None);
        assert_eq!(parsed.parent_id, Some(None));
    }

    #[test]
    fn preserves_trimmed_optional_and_omitted_fields() {
        let parsed: Sample =
            serde_json::from_str(r#"{"name": "  Math  ", "code": " M101 "}"#).unwrap();
        assert_eq!(parsed.name, "Math");
        assert_eq!(parsed.code.as_deref(), Some("M101"));
        assert_eq!(parsed.parent_id, None);
    }
}
