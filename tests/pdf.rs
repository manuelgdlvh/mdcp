use mdcp::worker::{Request, Response};
use tokio::sync::{mpsc, oneshot};

const SAMPLE_PDF: &str = "tests/fixtures/sample.pdf";
const SAMPLE_DOC: &str = "sample.pdf";
const FAKE_DOC: &str = "fake.pdf";

struct Server {
    tx: mpsc::Sender<Request>,
}

impl Server {
    async fn spawn() -> Self {
        let (tx, rx) = mpsc::channel(8);
        tokio::spawn(mdcp::worker::run_worker(rx));
        Self { tx }
    }

    async fn upload(&self, path: &str) -> Response {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(Request::UploadDocument {
                file_path: path.to_string(),
                reply: reply_tx,
            })
            .await
            .unwrap();
        reply_rx.await.unwrap()
    }

    async fn search(&self, document_name: &str, query: &str) -> Response {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(Request::Search {
                document_name: document_name.to_string(),
                query: query.to_string(),
                reply: reply_tx,
            })
            .await
            .unwrap();
        reply_rx.await.unwrap()
    }

    async fn get_page(&self, document_name: &str, page_number: u64) -> Response {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(Request::GetPage {
                document_name: document_name.to_string(),
                page_number,
                reply: reply_tx,
            })
            .await
            .unwrap();
        reply_rx.await.unwrap()
    }
}

// ---------------------------------------------------------------------------
// Upload
// ---------------------------------------------------------------------------

#[tokio::test]
async fn upload_pdf_succeeds() {
    let server = Server::spawn().await;
    let resp = server.upload(SAMPLE_PDF).await;

    match resp {
        Response::UploadResult { message } => {
            assert_eq!(message, format!("Successfully uploaded '{SAMPLE_DOC}' (14 pages)"));
        }
        other => panic!("expected UploadResult, got: {other:?}"),
    }
}

#[tokio::test]
async fn upload_fake_file_returns_error() {
    let server = Server::spawn().await;
    let resp = server.upload("/fake.pdf").await;

    match resp {
        Response::Error { message } => {
            assert_eq!(
                message,
                "Task failed: Parse error: Failed to load PDF: IO error: No such file or directory (os error 2)"
            );
        }
        other => panic!("expected Error, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

#[tokio::test]
async fn search_returns_expected_results() {
    let server = Server::spawn().await;
    server.upload(SAMPLE_PDF).await;

    let resp = server.search(SAMPLE_DOC, "SpiderMonkey").await;

    match resp {
        Response::SearchResult { results } => {
            assert_eq!(results.len(), 6);

            assert_eq!(results[0].page_number, 8);
            assert_eq!(results[0].score, 1.5192314);
            assert_eq!(
                results[0].snippet,
                "effectiveness of our approach, we have im- plemented a trace-based dynamic compiler for the <b>SpiderMonkey</b> JavaScript Virtual Machine (4). <b>SpiderMonkey</b> is the JavaScript VM embedded in Mozilla\u{2019}s"
            );

            assert_eq!(results[1].page_number, 11);
            assert_eq!(results[1].score, 1.4324687);
            assert_eq!(
                results[1].snippet,
                "Figure 10. Speedup vs. a baseline JavaScript interpreter (<b>SpiderMonkey</b>) for our trace-based JIT compiler, Apple\u{2019}s SquirrelFish Extreme inline threading interpreter and Google\u{2019}s V8 JS compiler. Our"
            );

            assert_eq!(results[2].page_number, 14);
            assert_eq!(results[2].score, 1.3453394);
            assert_eq!(
                results[2].snippet,
                "client - http://www.mozilla.com. [3] SPECJVM98 - http://www.spec.org/jvm98/. [4] <b>SpiderMonkey</b> (JavaScript-C) Engine - http://www.mozilla.org/js/<b>spidermonkey</b>/. [5] Surn\u{2019} Safari - Blog Archive"
            );

            assert_eq!(results[3].page_number, 10);
            assert_eq!(results[3].score, 1.3119655);
            assert_eq!(
                results[3].snippet,
                "6.5 Calling External Functions Like most interpreters, <b>SpiderMonkey</b> has a foreign function inter- face (FFI) that allows it to call C builtins and host system functions (e.g., web browser control and"
            );

            assert_eq!(results[4].page_number, 2);
            assert_eq!(results[4].score, 1.1473863);
            assert_eq!(
                results[4].snippet,
                "We implemented these techniques for an existing JavaScript in- terpreter, <b>SpiderMonkey</b>. We call the resulting tracing VM Trace- Monkey . TraceMonkey supports all the JavaScript features of Spi"
            );

            assert_eq!(results[5].page_number, 9);
            assert_eq!(results[5].score, 0.7717729);
            assert_eq!(
                results[5].snippet,
                "the interpreter directly and ef- ciently executes the fat opcodes. 6.4 Preemption <b>SpiderMonkey</b>, like many VMs, needs to preempt the user program periodically. The main reasons are to prevent innitely"
            );

            assert!(results.windows(2).all(|w| w[0].score >= w[1].score));
        }
        other => panic!("expected SearchResult, got: {other:?}"),
    }
}

#[tokio::test]
async fn search_gibberish_returns_empty() {
    let server = Server::spawn().await;
    server.upload(SAMPLE_PDF).await;

    let resp = server.search(SAMPLE_DOC, "xylophoneZebra42").await;

    match resp {
        Response::SearchResult { results } => {
            assert_eq!(results.len(), 0);
        }
        other => panic!("expected SearchResult, got: {other:?}"),
    }
}

#[tokio::test]
async fn search_fake_document_returns_error() {
    let server = Server::spawn().await;
    let resp = server.search(FAKE_DOC, "test").await;

    match resp {
        Response::Error { message } => {
            assert_eq!(message, format!("Search failed: Document not found: {FAKE_DOC}"));
        }
        other => panic!("expected Error, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Get page
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_page_returns_content() {
    let server = Server::spawn().await;
    server.upload(SAMPLE_PDF).await;

    let resp = server.get_page(SAMPLE_DOC, 1).await;

    let expected_text = include_str!("fixtures/pdf/sample_page_1.txt");

    match resp {
        Response::PageResult { page } => {
            assert_eq!(page.number, 1);
            assert_eq!(page.content, expected_text);
            assert_eq!(page.images.len(), 0);
        }
        other => panic!("expected PageResult, got: {other:?}"),
    }
}

#[tokio::test]
async fn get_page_invalid_number_returns_error() {
    let server = Server::spawn().await;
    server.upload(SAMPLE_PDF).await;

    let resp = server.get_page(SAMPLE_DOC, 999).await;

    match resp {
        Response::Error { message } => {
            assert_eq!(message, format!("Page 999 not found in '{SAMPLE_DOC}'"));
        }
        other => panic!("expected Error, got: {other:?}"),
    }
}

#[tokio::test]
async fn get_page_fake_document_returns_error() {
    let server = Server::spawn().await;
    let resp = server.get_page(FAKE_DOC, 1).await;

    match resp {
        Response::Error { message } => {
            assert_eq!(message, format!("Document '{FAKE_DOC}' not found"));
        }
        other => panic!("expected Error, got: {other:?}"),
    }
}
