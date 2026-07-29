use std::collections::HashMap;

use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::Value;
use tantivy::schema::{Field, NumericOptions, Schema as TantivySchema, STORED, TEXT};
use tantivy::snippet::SnippetGenerator;
use tantivy::{Index, IndexReader, TantivyDocument};

use crate::document::Document;

const INDEX_WRITER_MEMORY_BYTES: usize = 50_000_000;

pub struct SearchResult {
    pub page_number: u64,
    pub score: f32,
    pub snippet: String,
}

struct Schema {
    page_number: Field,
    content: Field,
}

impl Schema {
    fn build() -> (TantivySchema, Self) {
        let mut schema_builder = TantivySchema::builder();
        let page_number = schema_builder.add_u64_field(
            "page_number",
            NumericOptions::default().set_stored().set_indexed(),
        );
        let content = schema_builder.add_text_field("content", TEXT | STORED);
        let tantivy_schema = schema_builder.build();
        (tantivy_schema, Self { page_number, content })
    }
}

struct DocumentIndex {
    index: Index,
    reader: IndexReader,
    schema: Schema,
}

pub struct IndexStore {
    indexes: HashMap<String, DocumentIndex>,
}

impl IndexStore {
    pub fn new() -> Self {
        Self {
            indexes: HashMap::new(),
        }
    }

    pub fn build_index(&mut self, doc: &Document) -> anyhow::Result<()> {
        let (tantivy_schema, schema) = Schema::build();

        let index = Index::create_in_ram(tantivy_schema);
        let mut writer = index.writer(INDEX_WRITER_MEMORY_BYTES)?;

        for page in &doc.pages {
            let mut document = TantivyDocument::new();
            document.add_u64(schema.page_number, page.number);
            document.add_text(schema.content, &page.content);
            writer.add_document(document)?;
        }

        writer.commit()?;
        let reader = index.reader()?;

        self.indexes.insert(
            doc.file_name.clone(),
            DocumentIndex {
                index,
                reader,
                schema,
            },
        );

        Ok(())
    }

    pub fn search(
        &self,
        document_name: &str,
        query: &str,
        max_results: usize,
    ) -> anyhow::Result<Vec<SearchResult>> {
        let doc_index = self
            .indexes
            .get(document_name)
            .ok_or_else(|| anyhow::anyhow!("Document not found: {document_name}"))?;

        let searcher = doc_index.reader.searcher();
        let query_parser =
            QueryParser::for_index(&doc_index.index, vec![doc_index.schema.content]);
        let parsed_query = query_parser.parse_query(query)?;

        let top_docs = searcher.search(
            &*parsed_query,
            &TopDocs::with_limit(max_results).order_by_score(),
        )?;

        let mut snippet_generator =
            SnippetGenerator::create(&searcher, &*parsed_query, doc_index.schema.content)?;
        snippet_generator.set_max_num_chars(200);

        let mut results = Vec::new();
        for (score, doc_address) in top_docs {
            let document: TantivyDocument = searcher.doc(doc_address)?;
            let page_number = document
                .get_first(doc_index.schema.page_number)
                .and_then(|v| v.as_u64())
                .ok_or_else(|| anyhow::anyhow!("Missing page_number field in index"))?;
            let snippet = snippet_generator.snippet_from_doc(&document);
            results.push(SearchResult {
                page_number,
                score,
                snippet: snippet.to_html(),
            });
        }

        Ok(results)
    }
}
