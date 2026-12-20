//! Doc: docs/modules/error.md
use std::fmt;

#[derive(Debug)]
pub enum DevError {
    Cancelled,
    Usage(String),
    NotInteractive(String),
}

impl fmt::Display for DevError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DevError::Cancelled => write!(f, "cancelled"),
            DevError::Usage(m) | DevError::NotInteractive(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for DevError {}

pub fn exit_code(err: &anyhow::Error) -> i32 {
    match err.downcast_ref::<DevError>() {
        Some(DevError::Cancelled) => 130,
        Some(DevError::Usage(_)) | Some(DevError::NotInteractive(_)) => 2,
        None => 1,
    }
}

pub fn usage(msg: impl Into<String>) -> anyhow::Error {
    DevError::Usage(msg.into()).into()
}
