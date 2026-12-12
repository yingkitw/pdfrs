//! # PDF-CLI Library
//!
//! A comprehensive Rust library for reading, writing, and manipulating PDF documents.
//! This library provides functionality for:
//!
//! - **PDF Generation**: Create PDFs from markdown or raw text content
//! - **PDF Parsing**: Extract text and structure from existing PDFs
//! - **PDF Manipulation**: Merge, split, rotate, and reorder pages
//! - **Image Support**: Embed JPEG, PNG, and BMP images in PDFs
//! - **Annotations**: Add text, link, and highlight annotations
//! - **Forms**: Create interactive PDF forms with text fields, checkboxes, radio buttons, and dropdowns
//! - **Watermarks**: Add text or image watermarks to PDFs
//! - **Metadata**: Manage document metadata including custom fields
//! - **Security**: Add password protection and permissions to PDFs
//!
//! ## Quick Start
//!
//! ```rust
//! use pdfrs::pdf_generator;
//! use pdfrs::elements;
//!
//! // Parse markdown content
//! let markdown = "# Hello World\n\nThis is a test document.";
//! let elements = elements::parse_markdown(markdown);
//!
//! // Generate PDF
//! let layout = pdf_generator::PageLayout::portrait();
//! pdf_generator::create_pdf_from_elements_with_layout(
//!     "output.pdf",
//!     &elements,
//!     "Helvetica",
//!     12.0,
//!     layout,
//! ).expect("Failed to create PDF");
//! ```
//!
//! ## Modules
//!
//! - [`pdf`]: PDF document parsing and text extraction
//! - [`pdf_generator`]: PDF generation from elements and content streams
//! - [`pdf_ops`]: High-level PDF operations (merge, split, watermark, etc.)
//! - [`elements`]: Markdown parsing and element representation
//! - [`html`]: HTML-to-PDF conversion (lightweight parser → Element pipeline)
//! - [`markdown`]: Markdown to PDF conversion utilities
//! - [`pdf_to_md`]: Structured PDF → Markdown (headings, lists, code blocks)
//! - [`image`]: Image loading, parsing, and PDF embedding
//! - [`chart`]: Vector bar/line/pie charts from Markdown fences
//! - [`thesis`]: Academic folios, TOC expansion, citations
//! - [`comprehensive`]: Bundled multi-feature sample document
//! - [`compression`]: Data compression utilities
//! - [`security`]: PDF security, encryption, and permission management
//! - [`builder`]: Fluent builder API for ergonomic PDF creation
//! - [`streaming`]: Memory-efficient streaming PDF generation for large documents
//! - [`parallel`]: High-performance parallel PDF operations using Rayon
//! - [`optimization`]: PDF optimization profiles for different use cases (web, print, archive, ebook)
//! - [`linearize`]: Fast Web View / linearized PDF
//! - [`incremental`]: Append-only incremental PDF updates
//! - [`vector`]: Vector/SVG path drawing and full SVG document rendering
//! - [`search`]: Full-text search with per-hit bounding boxes
//! - [`redact`]: True content-stream redaction
//! - [`raster`]: Pure-Rust PDF page rasterization (PDF → PNG)
//! - [`plugin`]: Parser/generator plugins (e.g. callouts)
//!
//! ## Examples
//!
//! ### Creating a PDF from Markdown
//!
//! ```rust,no_run
//! use pdfrs::markdown;
//!
//! markdown::markdown_to_pdf_full(
//!     "input.md",
//!     "output.pdf",
//!     "Helvetica",
//!     12.0,
//!     pdfrs::pdf_generator::PageOrientation::Portrait,
//! ).expect("Failed to convert");
//! ```
//!
//! ### Merging PDFs
//!
//! ```rust,no_run
//! use pdfrs::pdf_ops;
//!
//! pdf_ops::merge_pdfs(
//!     &["file1.pdf", "file2.pdf"],
//!     "merged.pdf",
//! ).expect("Failed to merge");
//! ```
//!
//! ### Adding a Watermark
//!
//! ```rust,no_run
//! use pdfrs::pdf_ops;
//!
//! pdf_ops::watermark_pdf(
//!     "input.pdf",
//!     "output.pdf",
//!     "CONFIDENTIAL",
//!     48.0,
//!     0.3,
//! ).expect("Failed to add watermark");
//! ```
//!
//! ### Parallel PDF Operations
//!
//! ```rust,ignore
//! // Requires the `parallel` feature (enabled by default).
//! use pdfrs::parallel;
//!
//! // Merge multiple PDFs in parallel (loads inputs concurrently)
//! parallel::merge_pdfs_parallel(
//!     &["file1.pdf", "file2.pdf", "file3.pdf"],
//!     "merged.pdf",
//! ).expect("Failed to merge");
//!
//! // Extract text from multiple PDFs in parallel
//! let results = parallel::extract_text_parallel(&["doc1.pdf", "doc2.pdf"])
//!     .expect("Failed to extract text");
//! for (path, text) in results {
//!     println!("{}: {} characters", path, text.len());
//! }
//! ```
//!
//! ### PDF Optimization Profiles
//!
//! ```rust
//! use pdfrs::optimization::{OptimizationProfile, OptimizedPdfGenerator};
//!
//! // Create a web-optimized PDF (smallest file size)
//! let _pdf_gen = OptimizedPdfGenerator::new(OptimizationProfile::web());
//!
//! // Or create a print-optimized PDF (highest quality)
//! let _pdf_gen = OptimizedPdfGenerator::new(OptimizationProfile::print());
//!
//! // Or create a custom optimization profile
//! use pdfrs::optimization::{OptimizationSettings, CompressionLevel};
//! let settings = OptimizationSettings::new()
//!     .with_compression(CompressionLevel::High)
//!     .with_image_dpi(200);
//! let _pdf_gen = OptimizedPdfGenerator::new(OptimizationProfile::custom(settings));
//! ```

pub mod builder;
pub mod chart;
pub mod comprehensive;
pub mod compression;
pub mod elements;
pub mod error;
pub mod html;
pub mod hyphenate;
pub mod i18n;
pub mod image;
pub mod incremental;
pub mod linearize;
pub mod markdown;
pub mod optimization;
#[cfg(feature = "parallel")]
pub mod parallel;
pub mod pdf;
pub mod pdf_generator;
pub mod pdf_ops;
pub mod pdf_to_md;
pub mod plugin;
pub mod raster;
pub mod redact;
pub mod rtl;
pub mod search;
pub mod security;
pub mod streaming;
pub mod table_renderer;
pub mod thesis;
pub mod typeset;
pub mod vector;

pub use error::{PdfError, Result};

#[cfg(feature = "async")]
pub mod async_api;

#[cfg(feature = "api")]
pub mod api;

#[cfg(feature = "wasm")]
pub mod wasm;

#[cfg(feature = "python")]
mod python;

#[cfg(feature = "python")]
use pyo3::prelude::*;

#[cfg(feature = "python")]
#[pymodule]
#[pyo3(name = "_pdfrs")]
fn _pdfrs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    python::register(m)
}

#[cfg(test)]
mod tests {
    use crate::markdown::markdown_to_text;

    #[test]
    fn test_markdown_to_text() {
        let markdown = "# Header\n\nThis is **bold** and *italic* text.\n\n- Item 1\n- Item 2";
        let expected = "Header\nThis is bold and italic text.\n• Item 1\n• Item 2\n";
        let result = markdown_to_text(markdown);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_markdown_table_to_text() {
        let markdown = "| Name | Age |\n|------|-----|\n| John | 25  |\n| Jane | 30  |";
        let expected = "Name  Age  \n------  -----  \nJohn  25  \nJane  30  \n";
        let result = markdown_to_text(markdown);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_markdown_code_blocks() {
        let markdown = "Here is some code:\n\n```rust\nfn main() {\n    println!(\"Hello\");\n}\n```\n\nMore text.";
        let expected =
            "Here is some code:\n\nfn main() {\n    println!(\"Hello\");\n}\n\nMore text.\n";
        let result = markdown_to_text(markdown);
        assert_eq!(result, expected);
    }
}
