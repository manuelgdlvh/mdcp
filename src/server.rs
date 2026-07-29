use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::sync::{mpsc, oneshot};

use crate::worker::{Request, Response};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UploadDocumentParams {
    #[schemars(description = "Absolute path to the PDF file to upload")]
    pub file_path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchParams {
    #[schemars(description = "Name of the uploaded document to search in (the file name)")]
    pub document_name: String,
    #[schemars(description = "Full-text search query")]
    pub query: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetPageParams {
    #[schemars(description = "Name of the uploaded document (the file name)")]
    pub document_name: String,
    #[schemars(description = "Page number to retrieve (1-based)")]
    pub page_number: u64,
}

#[derive(Clone)]
pub struct Server {
    tx: mpsc::Sender<Request>,
}

impl Server {
    pub fn new(tx: mpsc::Sender<Request>) -> Self {
        Self { tx }
    }
}

#[tool_router(server_handler)]
impl Server {
    #[tool(description = "Upload a PDF document for indexing and searching. Returns the document name to use in subsequent search and get_page calls.")]
    async fn upload_document(
        &self,
        Parameters(params): Parameters<UploadDocumentParams>,
    ) -> String {
        let (reply_tx, reply_rx) = oneshot::channel();
        let request = Request::UploadDocument {
            file_path: params.file_path,
            reply: reply_tx,
        };

        if self.tx.send(request).await.is_err() {
            return "Error: worker is unavailable".to_string();
        }

        match reply_rx.await {
            Ok(Response::UploadResult { message }) => message,
            Ok(Response::Error { message }) => format!("Error: {message}"),
            _ => "Error: unexpected response".to_string(),
        }
    }

    #[tool(description = "Search for text across all pages in an uploaded document. Returns ranked results with page numbers, relevance scores, and text snippets.")]
    async fn search(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> String {
        let (reply_tx, reply_rx) = oneshot::channel();
        let request = Request::Search {
            document_name: params.document_name,
            query: params.query,
            reply: reply_tx,
        };

        if self.tx.send(request).await.is_err() {
            return "Error: worker is unavailable".to_string();
        }

        match reply_rx.await {
            Ok(Response::SearchResult { results }) => {
                serde_json::to_string_pretty(&results)
                    .unwrap_or_else(|e| format!("Error: serialization failed: {e}"))
            }
            Ok(Response::Error { message }) => format!("Error: {message}"),
            _ => "Error: unexpected response".to_string(),
        }
    }

    #[tool(description = "Get the full content of a specific page in an uploaded document, including text and embedded images (as base64-encoded PNG).")]
    async fn get_page(
        &self,
        Parameters(params): Parameters<GetPageParams>,
    ) -> String {
        let (reply_tx, reply_rx) = oneshot::channel();
        let request = Request::GetPage {
            document_name: params.document_name,
            page_number: params.page_number,
            reply: reply_tx,
        };

        if self.tx.send(request).await.is_err() {
            return "Error: worker is unavailable".to_string();
        }

        match reply_rx.await {
            Ok(Response::PageResult { page }) => {
                serde_json::to_string_pretty(&page)
                    .unwrap_or_else(|e| format!("Error: serialization failed: {e}"))
            }
            Ok(Response::Error { message }) => format!("Error: {message}"),
            _ => "Error: unexpected response".to_string(),
        }
    }

    #[tool(description = "Returns the full query syntax reference for the search tool. Use this to understand how to form advanced search queries with boolean operators, phrase matching, boosting, and more.")]
    async fn query_syntax(&self) -> String {
        r#"Tantivy Query Syntax Reference

BOOLEAN OPERATORS:
- AND: term1 AND term2 (both terms must be present)
- OR: term1 OR term2 (either term can be present, this is the DEFAULT operator)
- NOT: NOT term (exclude documents containing term)
- Prefix minus: -term (same as NOT term)

PHRASE QUERIES:
- Exact phrase: "hello world" (terms must appear consecutively)
- Slop phrase: "hello world"~2 (terms within 2 positions of each other)

BOOSTING:
- Boost a term: term^2.0 (increase relevance weight)

GROUPING:
- Parentheses: (term1 OR term2) AND term3

RANGE QUERIES:
- Inclusive: field:[min TO max]
- Exclusive: field:{min TO max}
- Mixed: field:[min TO max} or field:{min TO max]

FIELD-SPECIFIC:
- Target field: field_name:term

DEFAULT BEHAVIOR:
- Multiple space-separated terms use OR by default
- Queries search the 'content' field of indexed pages

EXAMPLES:
- "machine learning" -> exact phrase search
- algorithm AND optimization -> both terms must appear
- neural OR network -> either term can appear
- deep learning -tensorflow -> "deep learning" without "tensorflow"
- "natural language"^2 processing -> boost phrase relevance
- (rust OR python) AND performance -> grouped boolean query"#
            .to_string()
    }
}
