#[derive(Debug, PartialEq, Clone)]
pub enum Error {
    InvalidJson,
    InvalidJsonWithContext(String),
    UnexpectedEnd,
    InvalidNumber,
    InvalidString,
    InvalidArray,
    InvalidObject,
    NestingLimitExceeded,
    ItemNotFound,
    IndexOutOfBounds,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::InvalidJson => write!(f, "Invalid JSON"),
            Error::InvalidJsonWithContext(msg) => write!(f, "Invalid JSON: {}", msg),
            Error::UnexpectedEnd => write!(f, "Unexpected end of input"),
            Error::InvalidNumber => write!(f, "Invalid number"),
            Error::InvalidString => write!(f, "Invalid string"),
            Error::InvalidArray => write!(f, "Invalid array"),
            Error::InvalidObject => write!(f, "Invalid object"),
            Error::NestingLimitExceeded => write!(f, "Nesting limit exceeded"),
            Error::ItemNotFound => write!(f, "Item not found"),
            Error::IndexOutOfBounds => write!(f, "Index out of bounds"),
        }
    }
}

impl std::error::Error for Error {}
