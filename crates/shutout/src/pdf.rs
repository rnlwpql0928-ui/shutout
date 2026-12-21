use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
};

use anyhow::{anyhow, bail, Context, Result};

use pdf_extract::{output_doc_page, Document, PlainTextOutput};

use crate::write_json;

pub fn run(path: &Path, output: &Path) -> Result<()> {
    let opened = catch_unwind(|| -> Result<Document> {
        let mut document = Document::load(path)?;
        if document.is_encrypted() {
            document.decrypt("")?;
        }
        Ok(document)
    });
    let document = opened
        .map_err(|_| anyhow!("pdf-extract panicked opening {}", path.display()))?
        .with_context(|| format!("opening {}", path.display()))?;
    let mut pages = Vec::new();
    let mut failures = Vec::new();
    for page in document.get_pages().into_keys() {
        // Only the current page's output is mutable during extraction.
        let extracted = catch_unwind(AssertUnwindSafe(|| {
            let mut text = String::new();
            output_doc_page(&document, &mut PlainTextOutput::new(&mut text), page)?;
            Ok::<_, pdf_extract::OutputError>(text)
        }));
        match extracted {
            Ok(Ok(text)) => pages.push(text),
            Ok(Err(error)) => {
                failures.push(format!("page {page}: {error}"));
                pages.push(String::new());
            }
            Err(_) => {
                failures.push(format!("page {page}: pdf-extract panicked"));
                pages.push(String::new());
            }
        }
    }
    write_json(output, &pages)?;
    if !failures.is_empty() {
        bail!(
            "partial extraction of {} written to {}; {}",
            path.display(),
            output.display(),
            failures.join(", ")
        );
    }
    Ok(())
}
