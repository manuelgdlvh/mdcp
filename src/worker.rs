use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use tokio::sync::{mpsc, oneshot};

use crate::document::{Document, Page};
use crate::index::IndexStore;
use crate::parser;

pub enum Request {
    UploadDocument {
        file_path: String,
        reply: oneshot::Sender<Response>,
    },
    Search {
        document_name: String,
        query: String,
        reply: oneshot::Sender<Response>,
    },
    GetPage {
        document_name: String,
        page_number: u64,
        reply: oneshot::Sender<Response>,
    },
}

#[derive(Debug)]
pub enum Response {
    UploadResult { message: String },
    SearchResult { results: Vec<SearchResultEntry> },
    PageResult { page: Page },
    Error { message: String },
}

#[derive(Debug, Serialize)]
pub struct SearchResultEntry {
    pub page_number: u64,
    pub score: f32,
    pub snippet: String,
}

pub async fn run_worker(mut rx: mpsc::Receiver<Request>) {
    let mut documents: HashMap<String, Document> = HashMap::new();
    let mut index_store = IndexStore::new();

    while let Some(request) = rx.recv().await {
        match request {
            Request::UploadDocument { file_path, reply } => {
                let path = Path::new(&file_path);
                let result = parser::get_parser(path).and_then(|parser| parser.parse(path));
                let response = match result {
                    Ok(doc) => match index_store.build_index(&doc) {
                        Ok(()) => {
                            let msg = format!(
                                "Successfully uploaded '{}' ({} pages)",
                                doc.file_name,
                                doc.pages.len()
                            );
                            documents.insert(doc.file_name.clone(), doc);
                            Response::UploadResult { message: msg }
                        }
                        Err(e) => Response::Error {
                            message: format!("Indexing failed: {e}"),
                        },
                    },
                    Err(e) => Response::Error {
                        message: format!("Task failed: {e}"),
                    },
                };
                let _ = reply.send(response);
            }
            Request::Search {
                document_name,
                query,
                reply,
            } => {
                let response = match index_store.search(&document_name, &query, 10) {
                    Ok(results) => Response::SearchResult {
                        results: results
                            .into_iter()
                            .map(|r| SearchResultEntry {
                                page_number: r.page_number,
                                score: r.score,
                                snippet: r.snippet,
                            })
                            .collect(),
                    },
                    Err(e) => Response::Error {
                        message: format!("Search failed: {e}"),
                    },
                };
                let _ = reply.send(response);
            }
            Request::GetPage {
                document_name,
                page_number,
                reply,
            } => {
                let response = match documents.get(&document_name) {
                    Some(doc) => {
                        match doc.pages.binary_search_by_key(&page_number, |p| p.number) {
                            Ok(idx) => Response::PageResult {
                                page: doc.pages[idx].clone(),
                            },
                            Err(_) => Response::Error {
                                message: format!(
                                    "Page {page_number} not found in '{document_name}'"
                                ),
                            },
                        }
                    }
                    None => Response::Error {
                        message: format!("Document '{document_name}' not found"),
                    },
                };
                let _ = reply.send(response);
            }
        }
    }
}
