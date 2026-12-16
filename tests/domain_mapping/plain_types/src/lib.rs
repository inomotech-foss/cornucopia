//! Domain-mapped types without any PostgreSQL traits, for `via-base` mappings.

/// Stricter than the `imsi` domain: it also requires a leading `9`, so a value the domain
/// accepts can still fail to decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imsi(String);

/// The `priority` domain over `smallint`, limited to 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Priority(i16);

impl Imsi {
    pub fn new(text: &str) -> Result<Self, &'static str> {
        Self::try_from(text.to_owned())
    }
}

impl AsRef<str> for Imsi {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Imsi {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() == 15 && text.starts_with('9') && text.bytes().all(|b| b.is_ascii_digit()) {
            Ok(Self(text))
        } else {
            Err("expected 15 digits starting with 9")
        }
    }
}

impl Priority {
    pub fn new(value: i16) -> Result<Self, &'static str> {
        Self::try_from(value)
    }
}

impl From<&Priority> for i16 {
    fn from(priority: &Priority) -> Self {
        priority.0
    }
}

impl TryFrom<i16> for Priority {
    type Error = &'static str;

    fn try_from(value: i16) -> Result<Self, Self::Error> {
        if (1..=5).contains(&value) {
            Ok(Self(value))
        } else {
            Err("expected a priority from 1 to 5")
        }
    }
}
