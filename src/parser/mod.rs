pub mod pdf;

use crate::document::Document;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("Unsupported file format: {0}")]
    UnsupportedFormat(String),
    #[error("Parse error: {0}")]
    ParseFailed(String),
}

pub trait Parser {
    fn parse(&self, file_path: &Path) -> Result<Document, ParseError>;
}

enum FileType {
    Pdf,
}

impl FileType {
    fn from_extension(ext: &str) -> Option<Self> {
        match ext {
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}

pub fn get_parser(path: &Path) -> Result<Box<dyn Parser>, ParseError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| ParseError::UnsupportedFormat("no extension".to_string()))?;

    let file_type = FileType::from_extension(ext)
        .ok_or_else(|| ParseError::UnsupportedFormat(ext.to_string()))?;

    match file_type {
        FileType::Pdf => Ok(Box::new(pdf::PdfParser::new())),
    }
}
