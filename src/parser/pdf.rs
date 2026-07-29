use std::path::Path;

use lopdf::Document as LopdfDocument;

use super::ParseError;
use crate::document::{Document, Metadata, Page};

pub struct PdfParser;

impl PdfParser {
    pub fn new() -> Self {
        Self
    }
}

impl super::Parser for PdfParser {
    fn parse(&self, file_path: &Path) -> Result<Document, ParseError> {
        let pdf_doc = LopdfDocument::load(file_path)
            .map_err(|e| ParseError::ParseFailed(format!("Failed to load PDF: {e}")))?;

        let file_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| ParseError::ParseFailed("Missing or invalid file name".to_string()))?
            .to_string();

        let page_count = pdf_doc.get_pages().len() as u32;

        let mut pages = Vec::new();
        for page_num in 1..=page_count {
            let content = pdf_doc.extract_text(&[page_num]).unwrap_or_default();

            pages.push(Page {
                number: page_num as u64,
                content,
                images: Vec::new(),
            });
        }

        Ok(Document {
            file_name,
            metadata: Metadata { page_count },
            pages,
        })
    }
}
