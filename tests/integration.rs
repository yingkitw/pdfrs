use pdfrs::builder::PdfBuilder;
use pdfrs::pdf::PdfDocument;
use std::path::Path;

#[cfg(feature = "parallel")]
use pdfrs::parallel;

fn create_test_pdf(path: &str, title: &str) {
    let elements = vec![
        pdfrs::elements::Element::Heading {
            text: title.to_string(),
            level: 1,
        },
        pdfrs::elements::Element::Paragraph {
            text: format!("This is a test document: {}", title),
        },
    ];
    pdfrs::pdf_generator::create_pdf_from_elements_with_layout(
        path,
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();
}

#[cfg(feature = "parallel")]
#[test]
fn test_parallel_merge_pdfs() {
    let pdf1 = "tests/output/int_merge1.pdf";
    let pdf2 = "tests/output/int_merge2.pdf";
    let merged = "tests/output/int_merged.pdf";

    std::fs::create_dir_all("tests/output").unwrap();

    create_test_pdf(pdf1, "Document 1");
    create_test_pdf(pdf2, "Document 2");

    assert!(Path::new(pdf1).exists());
    assert!(Path::new(pdf2).exists());

    let result = parallel::merge_pdfs_parallel(&[pdf1, pdf2], merged);
    assert!(result.is_ok(), "Parallel merge failed: {:?}", result.err());
    assert!(Path::new(merged).exists(), "Merged PDF was not created");

    // Verify the merged PDF is valid and has combined pages
    let doc = PdfDocument::load_from_file(merged).unwrap();
    assert!(!doc.objects.is_empty());

    // Cleanup
    std::fs::remove_file(pdf1).ok();
    std::fs::remove_file(pdf2).ok();
    std::fs::remove_file(merged).ok();
}

#[test]
fn test_builder_api_generates_valid_pdf() {
    let result = PdfBuilder::new()
        .add_heading("Integration Test", 1)
        .add_paragraph("This tests the builder API.")
        .add_code_block("fn main() {}", "rust")
        .add_list_item("Item 1", 0)
        .add_ordered_item(1, "Ordered item", 0)
        .add_horizontal_rule()
        .add_page_break()
        .build_bytes();

    assert!(result.is_ok());
    let bytes = result.unwrap();
    assert!(bytes.len() > 100);
    assert!(bytes.starts_with(b"%PDF"));
}

#[test]
fn test_builder_api_with_layout() {
    let result = PdfBuilder::new()
        .with_layout(pdfrs::pdf_generator::PageLayout::landscape())
        .with_margins(50.0)
        .add_heading("Landscape", 1)
        .build_bytes();

    assert!(result.is_ok());
}

#[test]
fn test_optimized_pdf_generator_compression() {
    let elements = vec![pdfrs::elements::Element::Paragraph {
        text: "This is a test document for compression. ".repeat(50),
    }];

    // Web profile (high compression + linearize)
    let web_gen = pdfrs::optimization::OptimizedPdfGenerator::new(
        pdfrs::optimization::OptimizationProfile::web(),
    );
    let web_bytes = web_gen.generate_bytes(&elements).unwrap();

    // Print profile (low compression, no linearize)
    let print_gen = pdfrs::optimization::OptimizedPdfGenerator::new(
        pdfrs::optimization::OptimizationProfile::print(),
    );
    let print_bytes = print_gen.generate_bytes(&elements).unwrap();

    assert!(web_bytes.starts_with(b"%PDF"));
    assert!(print_bytes.starts_with(b"%PDF"));
    assert!(
        pdfrs::linearize::is_linearized(&web_bytes),
        "Web profile should emit a linearized PDF"
    );
    assert!(!pdfrs::linearize::is_linearized(&print_bytes));

    // Compare stream compression without linearization overhead (tiny docs grow when linearized)
    let web_nol_settings = pdfrs::optimization::OptimizationProfile::web()
        .settings()
        .with_linearize(false);
    let web_nol = pdfrs::optimization::OptimizedPdfGenerator::new(
        pdfrs::optimization::OptimizationProfile::custom(web_nol_settings),
    )
    .generate_bytes(&elements)
    .unwrap();
    assert!(
        web_nol.len() <= print_bytes.len(),
        "Web compression without linearize ({}) should not exceed print ({})",
        web_nol.len(),
        print_bytes.len()
    );

    // Verify compressed PDFs are valid by parsing them
    let temp_web = "tests/output/int_web.pdf";
    let temp_print = "tests/output/int_print.pdf";
    std::fs::create_dir_all("tests/output").unwrap();
    std::fs::write(temp_web, &web_bytes).unwrap();
    std::fs::write(temp_print, &print_bytes).unwrap();

    let web_doc = pdfrs::pdf::PdfDocument::load_from_file(temp_web).unwrap();
    let print_doc = pdfrs::pdf::PdfDocument::load_from_file(temp_print).unwrap();

    assert!(!web_doc.objects.is_empty());
    assert!(!print_doc.objects.is_empty());

    std::fs::remove_file(temp_web).ok();
    std::fs::remove_file(temp_print).ok();
}

#[test]
fn test_streaming_pdf_generator() {
    let output = "tests/output/int_streaming.pdf";
    std::fs::create_dir_all("tests/output").unwrap();

    let mut pdf_gen = pdfrs::streaming::StreamingPdfGenerator::new(
        output,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();

    pdf_gen.add_heading("Streaming Test", 1).unwrap();
    pdf_gen.add_paragraph("This is paragraph one.").unwrap();
    pdf_gen.add_paragraph("This is paragraph two.").unwrap();
    pdf_gen.finish().unwrap();

    assert!(std::path::Path::new(output).exists());

    // Verify it's a valid PDF that can be parsed
    let doc = pdfrs::pdf::PdfDocument::load_from_file(output).unwrap();
    assert!(!doc.objects.is_empty());

    std::fs::remove_file(output).ok();
}

#[test]
fn test_digital_signature_sign_and_verify() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    let input_pdf = format!("{}/tests/fixtures/simple.pdf", base);
    let signed_pdf = format!("{}/signed_test.pdf", out_dir);

    // Create a simple PDF first if the fixture doesn't exist
    if !std::path::Path::new(&input_pdf).exists() {
        let elements = vec![
            pdfrs::elements::Element::Heading {
                text: "Test Document".to_string(),
                level: 1,
            },
            pdfrs::elements::Element::Paragraph {
                text: "This is a test document for digital signatures.".to_string(),
            },
        ];
        pdfrs::pdf_generator::create_pdf_from_elements_with_layout(
            &input_pdf,
            &elements,
            "Helvetica",
            12.0,
            pdfrs::pdf_generator::PageLayout::portrait(),
        )
        .unwrap();
    }

    // Sign the PDF
    let sig = pdfrs::security::DigitalSignature::new("Test Signer")
        .with_reason("Testing digital signatures")
        .with_location("Test Location");

    pdfrs::pdf_ops::sign_pdf(&input_pdf, &signed_pdf, &sig).unwrap();

    assert!(std::path::Path::new(&signed_pdf).exists());
    assert!(std::fs::metadata(&signed_pdf).unwrap().len() > 0);

    // Verify the signature
    let signatures = pdfrs::pdf_ops::verify_pdf_signature(&signed_pdf).unwrap();
    assert!(!signatures.is_empty(), "Should find at least one signature");

    let sig_info = &signatures[0];
    assert_eq!(sig_info.signer_name, "Test Signer");
    assert_eq!(
        sig_info.reason.as_deref(),
        Some("Testing digital signatures")
    );
    assert_eq!(sig_info.location.as_deref(), Some("Test Location"));

    std::fs::remove_file(&signed_pdf).ok();
}

#[test]
fn test_extract_tables_from_pdf() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    let table_pdf = format!("{}/table_test.pdf", out_dir);

    // Create a PDF with a simple table using table rows
    let elements = vec![
        pdfrs::elements::Element::TableRow {
            cells: vec!["Name".to_string(), "Age".to_string(), "City".to_string()],
            is_separator: false,
            alignments: vec![
                pdfrs::elements::TableAlignment::Left,
                pdfrs::elements::TableAlignment::Center,
                pdfrs::elements::TableAlignment::Right,
            ],
            colspans: Vec::new(),
            rowspans: Vec::new(),
        },
        pdfrs::elements::Element::TableRow {
            cells: vec![
                "Alice".to_string(),
                "30".to_string(),
                "New York".to_string(),
            ],
            is_separator: false,
            alignments: vec![],
            colspans: Vec::new(),
            rowspans: Vec::new(),
        },
        pdfrs::elements::Element::TableRow {
            cells: vec!["Bob".to_string(), "25".to_string(), "London".to_string()],
            is_separator: false,
            alignments: vec![],
            colspans: Vec::new(),
            rowspans: Vec::new(),
        },
    ];

    pdfrs::pdf_generator::create_pdf_from_elements_with_layout(
        &table_pdf,
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();

    // Extract tables
    let tables = pdfrs::pdf_ops::extract_tables_from_pdf(&table_pdf).unwrap();
    assert!(!tables.is_empty(), "Should find at least one table");

    let csv = &tables[0];
    assert!(
        csv.contains("Name") || csv.contains("Alice"),
        "CSV should contain table data"
    );

    std::fs::remove_file(&table_pdf).ok();
}

#[test]
fn test_form_field_detect_and_fill() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    let form_pdf = format!("{}/form_detect_test.pdf", out_dir);
    let filled_pdf = format!("{}/form_filled_test.pdf", out_dir);

    // Create a PDF with form fields
    let elements = vec![pdfrs::elements::Element::Paragraph {
        text: "Please fill out the form.".to_string(),
    }];

    let form_fields = vec![
        pdfrs::pdf_ops::FormField {
            name: "firstName".to_string(),
            field_type: pdfrs::pdf_ops::FormFieldType::Text,
            x: 100.0,
            y: 700.0,
            width: 200.0,
            height: 20.0,
            default_value: Some("Default".to_string()),
            options: vec![],
            required: true,
        },
        pdfrs::pdf_ops::FormField {
            name: "age".to_string(),
            field_type: pdfrs::pdf_ops::FormFieldType::Text,
            x: 100.0,
            y: 670.0,
            width: 50.0,
            height: 20.0,
            default_value: None,
            options: vec![],
            required: false,
        },
    ];

    pdfrs::pdf_generator::create_pdf_from_elements_with_layout(
        &format!("{}/tmp_form_base.pdf", out_dir),
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();

    // Use create_pdf_with_form_fields to build a proper form PDF
    pdfrs::pdf_ops::create_pdf_with_form_fields(
        &form_pdf,
        "Please fill out the form.",
        &form_fields,
    )
    .unwrap();

    // Detect fields
    let detected = pdfrs::pdf_ops::detect_form_fields(&form_pdf).unwrap();
    assert!(!detected.is_empty(), "Should detect form fields");

    let first_name = detected.iter().find(|f| f.name == "firstName");
    assert!(first_name.is_some(), "Should find firstName field");
    assert_eq!(first_name.unwrap().field_type, "text");
    assert_eq!(first_name.unwrap().value.as_deref(), Some("Default"));

    // Fill fields
    let mut values = std::collections::HashMap::new();
    values.insert("firstName".to_string(), "Alice".to_string());
    values.insert("age".to_string(), "30".to_string());

    pdfrs::pdf_ops::fill_form_fields(&form_pdf, &filled_pdf, &values).unwrap();

    // Verify filled values
    let filled = pdfrs::pdf_ops::detect_form_fields(&filled_pdf).unwrap();
    let filled_first = filled.iter().find(|f| f.name == "firstName");
    assert!(filled_first.is_some());
    assert_eq!(filled_first.unwrap().value.as_deref(), Some("Alice"));

    let filled_age = filled.iter().find(|f| f.name == "age");
    assert!(filled_age.is_some());
    assert_eq!(filled_age.unwrap().value.as_deref(), Some("30"));

    std::fs::remove_file(&form_pdf).ok();
    std::fs::remove_file(&filled_pdf).ok();
    std::fs::remove_file(format!("{}/tmp_form_base.pdf", out_dir)).ok();
}

#[test]
fn test_detect_document_structure() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    let struct_pdf = format!("{}/structure_test.pdf", out_dir);

    // Create a PDF with clear heading hierarchy using markdown
    let markdown = r#"# Introduction

This is the introduction paragraph.

## Background

Some background text here.
More background text.

## Methods

Method description goes here.

# Results

Result paragraph one.
Result paragraph two.
"#;

    let elements = pdfrs::elements::parse_markdown(markdown);
    pdfrs::pdf_generator::create_pdf_from_elements_with_layout(
        &struct_pdf,
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();

    // Detect structure
    let structure = pdfrs::pdf_ops::detect_document_structure(&struct_pdf).unwrap();

    // Should detect at least some headings (H1 and H2 sizes differ from body)
    assert!(
        !structure.headings.is_empty(),
        "Should detect headings in structured PDF"
    );

    // Check that "Introduction" or "Results" is found as a heading
    let has_intro = structure
        .headings
        .iter()
        .any(|h| h.text.contains("Introduction"));
    let has_results = structure
        .headings
        .iter()
        .any(|h| h.text.contains("Results"));
    assert!(
        has_intro || has_results,
        "Should detect 'Introduction' or 'Results' heading, got: {:?}",
        structure.headings
    );

    // Sections should exist matching headings
    assert!(!structure.sections.is_empty(), "Should have sections");

    std::fs::remove_file(&struct_pdf).ok();
}

#[test]
fn test_optimize_pdf_recompression() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    let source_pdf = format!("{}/opt_source.pdf", out_dir);
    let optimized_pdf = format!("{}/opt_output.pdf", out_dir);

    // Create a PDF with content
    let markdown = r#"# Optimization Test

This is a test paragraph for PDF optimization.
It contains enough text to create a multi-page document.

## Section Two

More text here to fill the page.
And even more text to ensure we have content streams.
"#;
    let elements = pdfrs::elements::parse_markdown(markdown);
    pdfrs::pdf_generator::create_pdf_from_elements_with_layout(
        &source_pdf,
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();

    let _original_size = std::fs::metadata(&source_pdf).unwrap().len();

    // Optimize with Web profile (high compression)
    let profile = pdfrs::optimization::OptimizationProfile::Web;
    let settings = profile.settings();
    let pdf_bytes = std::fs::read(&source_pdf).unwrap();
    let optimized = pdfrs::optimization::optimize_pdf_bytes(&pdf_bytes, settings).unwrap();
    std::fs::write(&optimized_pdf, &optimized).unwrap();

    // Verify optimized PDF is valid and can be loaded
    let doc = pdfrs::pdf::PdfDocument::load_from_file(&optimized_pdf).unwrap();
    assert!(!doc.objects.is_empty(), "Optimized PDF should have objects");

    // Verify text can still be extracted
    let text = doc.get_text().unwrap();
    assert!(
        text.contains("Optimization Test"),
        "Optimized PDF should still contain original text"
    );

    // For small text-only PDFs, recompression may not always reduce size,
    // but it should not corrupt the document.
    assert!(
        optimized.len() > 100,
        "Optimized PDF should be non-trivial in size"
    );

    std::fs::remove_file(&source_pdf).ok();
    std::fs::remove_file(&optimized_pdf).ok();
}

#[test]
fn test_extract_images_from_pdf() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    // Create a minimal 1x1 BMP file programmatically
    let bmp_path = format!("{}/test_image.bmp", out_dir);
    let mut bmp_data = Vec::new();
    // BMP file header (14 bytes)
    bmp_data.extend_from_slice(b"BM"); // signature
    bmp_data.extend_from_slice(&70_u32.to_le_bytes()); // file size
    bmp_data.extend_from_slice(&[0, 0]); // reserved
    bmp_data.extend_from_slice(&[0, 0]); // reserved
    bmp_data.extend_from_slice(&54_u32.to_le_bytes()); // offset to pixel data
    // DIB header (BITMAPINFOHEADER, 40 bytes)
    bmp_data.extend_from_slice(&40_u32.to_le_bytes()); // header size
    bmp_data.extend_from_slice(&1_u32.to_le_bytes()); // width
    bmp_data.extend_from_slice(&1_u32.to_le_bytes()); // height
    bmp_data.extend_from_slice(&1_u16.to_le_bytes()); // planes
    bmp_data.extend_from_slice(&24_u16.to_le_bytes()); // bits per pixel
    bmp_data.extend_from_slice(&0_u32.to_le_bytes()); // compression (none)
    bmp_data.extend_from_slice(&0_u32.to_le_bytes()); // image size
    bmp_data.extend_from_slice(&2835_u32.to_le_bytes()); // X pixels per meter
    bmp_data.extend_from_slice(&2835_u32.to_le_bytes()); // Y pixels per meter
    bmp_data.extend_from_slice(&0_u32.to_le_bytes()); // colors used
    bmp_data.extend_from_slice(&0_u32.to_le_bytes()); // important colors
    // Pixel data: 1 pixel (3 bytes) + 1 byte padding to 4-byte boundary
    bmp_data.extend_from_slice(&[0xFF, 0x00, 0x00, 0x00]);
    std::fs::write(&bmp_path, &bmp_data).unwrap();

    // Embed the image in a PDF
    let image_pdf = format!("{}/image_embed_test.pdf", out_dir);
    pdfrs::image::add_image_to_pdf(&image_pdf, &bmp_path, 100.0, 100.0, 50.0, 50.0).unwrap();

    // Extract images from the PDF
    let extract_dir = format!("{}/extracted_test_images", out_dir);
    let extracted = pdfrs::pdf_ops::extract_images_from_pdf(&image_pdf, &extract_dir).unwrap();

    assert!(
        !extracted.is_empty(),
        "Should extract at least one image from the PDF"
    );

    // Cleanup
    std::fs::remove_file(&bmp_path).ok();
    std::fs::remove_file(&image_pdf).ok();
    std::fs::remove_dir_all(&extract_dir).ok();
}

#[test]
fn test_font_subsetting_reduces_file_size() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    let subset_pdf = format!("{}/subset_font.pdf", out_dir);
    let nosubset_pdf = format!("{}/nosubset_font.pdf", out_dir);

    // Use Unicode characters to trigger font embedding
    let markdown = r"# Unicode Test

Hello with unicode: α β γ δ ε
And some CJK: 中文测试
Math symbols: ∫ ∑ ∏ √
";
    let elements = pdfrs::elements::parse_markdown(markdown);

    // Use custom settings with identical compression but different subset_fonts
    let settings_subset = pdfrs::optimization::OptimizationSettings::new()
        .with_compression(pdfrs::optimization::CompressionLevel::Medium)
        .with_embed_fonts(true)
        .with_subset_fonts(true);
    let generator_subset = pdfrs::optimization::OptimizedPdfGenerator::new(
        pdfrs::optimization::OptimizationProfile::Custom(settings_subset),
    )
    .with_layout(pdfrs::pdf_generator::PageLayout::portrait());
    generator_subset.generate(&elements, &subset_pdf).unwrap();

    let settings_nosubset = pdfrs::optimization::OptimizationSettings::new()
        .with_compression(pdfrs::optimization::CompressionLevel::Medium)
        .with_embed_fonts(true)
        .with_subset_fonts(false);
    let generator_nosubset = pdfrs::optimization::OptimizedPdfGenerator::new(
        pdfrs::optimization::OptimizationProfile::Custom(settings_nosubset),
    )
    .with_layout(pdfrs::pdf_generator::PageLayout::portrait());
    generator_nosubset
        .generate(&elements, &nosubset_pdf)
        .unwrap();

    // Both should be valid PDFs
    let doc_subset = pdfrs::pdf::PdfDocument::load_from_file(&subset_pdf).unwrap();
    let doc_nosubset = pdfrs::pdf::PdfDocument::load_from_file(&nosubset_pdf).unwrap();
    assert!(!doc_subset.objects.is_empty());
    assert!(!doc_nosubset.objects.is_empty());

    // Both should contain an embedded font (FontFile2)
    let subset_has_font = doc_subset
        .to_bytes()
        .windows(10)
        .any(|w| w == b"/FontFile2");
    let nosubset_has_font = doc_nosubset
        .to_bytes()
        .windows(10)
        .any(|w| w == b"/FontFile2");
    assert!(subset_has_font, "Subset PDF should contain embedded font");
    assert!(
        nosubset_has_font,
        "No-subset PDF should contain embedded font"
    );

    // The subsetted PDF should be smaller or equal in size
    let size_subset = std::fs::metadata(&subset_pdf).unwrap().len();
    let size_nosubset = std::fs::metadata(&nosubset_pdf).unwrap().len();
    assert!(
        size_subset <= size_nosubset,
        "Subsetted PDF ({}) should be smaller than or equal to non-subsetted PDF ({})",
        size_subset,
        size_nosubset
    );

    std::fs::remove_file(&subset_pdf).ok();
    std::fs::remove_file(&nosubset_pdf).ok();
}

#[test]
fn test_pdf_2_0_version_header() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{}/target/test_output", base);
    std::fs::create_dir_all(&out_dir).unwrap();

    let pdf_v14_path = format!("{}/version_1_4.pdf", out_dir);
    let pdf_v20_path = format!("{}/version_2_0.pdf", out_dir);

    let markdown = "# Version Test\n\nHello world.";
    let elements = pdfrs::elements::parse_markdown(markdown);

    // Generate PDF 1.4 (default)
    let layout_v14 = pdfrs::pdf_generator::PageLayout::portrait();
    let bytes_v14 =
        pdfrs::pdf_generator::generate_pdf_bytes(&elements, "Helvetica", 12.0, layout_v14).unwrap();
    std::fs::write(&pdf_v14_path, &bytes_v14).unwrap();

    // Generate PDF 2.0
    let layout_v20 = pdfrs::pdf_generator::PageLayout::portrait()
        .with_version(pdfrs::pdf_generator::PdfVersion::V2_0);
    let bytes_v20 =
        pdfrs::pdf_generator::generate_pdf_bytes(&elements, "Helvetica", 12.0, layout_v20).unwrap();
    std::fs::write(&pdf_v20_path, &bytes_v20).unwrap();

    // Verify headers
    assert!(
        bytes_v14.starts_with(b"%PDF-1.4"),
        "Default PDF should be 1.4"
    );
    assert!(
        bytes_v20.starts_with(b"%PDF-2.0"),
        "Explicit version should be 2.0"
    );

    // Both should be valid, loadable PDFs
    let doc_v14 = pdfrs::pdf::PdfDocument::load_from_bytes(&bytes_v14).unwrap();
    let doc_v20 = pdfrs::pdf::PdfDocument::load_from_bytes(&bytes_v20).unwrap();
    assert!(!doc_v14.objects.is_empty());
    assert!(!doc_v20.objects.is_empty());

    // Text should be extractable from both
    let text_v14 = doc_v14.get_text().unwrap();
    let text_v20 = doc_v20.get_text().unwrap();
    assert!(text_v14.contains("Version Test"));
    assert!(text_v20.contains("Version Test"));

    std::fs::remove_file(&pdf_v14_path).ok();
    std::fs::remove_file(&pdf_v20_path).ok();
}

#[test]
fn test_javascript_sandbox_pdf_bytes() {
    std::fs::create_dir_all("tests/output").ok();
    let path = "tests/output/int_sandbox.pdf";
    create_test_pdf(path, "Sandbox Integration");

    let bytes = std::fs::read(path).unwrap();
    let (sandboxed, report) = pdfrs::pdf::sandbox_pdf_bytes(&bytes).unwrap();

    assert!(
        report.clean,
        "Generated PDF should remain clean after sandbox pass"
    );
    assert!(pdfrs::pdf::validate_pdf_bytes(&sandboxed).valid);

    std::fs::remove_file(path).ok();
}

#[test]
fn test_screen_reader_compliance_tagged_pdf() {
    let md = "# Accessibility Report\n\n\
        This document tests screen reader compliance.\n\n\
        ## Features\n\n\
        - Headings and lists\n\
        - Paragraph text\n\n\
        | Name | Value |\n\
        |------|-------|\n\
        | A    | 1     |\n";

    let elements = pdfrs::elements::parse_markdown(md);
    let layout = pdfrs::pdf_generator::PageLayout::portrait();
    let opts = pdfrs::pdf_generator::AccessibilityOptions::new()
        .with_tagged_pdf(true)
        .with_language("en-US".to_string())
        .with_title("Screen Reader Compliance Test".to_string());

    let bytes =
        pdfrs::pdf_generator::generate_tagged_pdf_bytes(&elements, "Helvetica", 12.0, layout, opts)
            .unwrap();

    let report = pdfrs::pdf::check_screen_reader_compliance_bytes(&bytes);
    assert!(
        report.compliant,
        "Tagged PDF should pass screen reader checks: {:?}",
        report.issues
    );
    assert!(report.text_extractable);
    assert!(report.extracted_text_length > 20);
    assert!(report.pdf_ua.compliant);

    let doc = pdfrs::pdf::PdfDocument::load_from_bytes(&bytes).unwrap();
    let text = doc.get_text().unwrap();
    assert!(text.contains("Accessibility Report"));
    assert!(text.contains("screen reader"));
}

#[test]
fn test_certificate_sign_and_extract() {
    let base = env!("CARGO_MANIFEST_DIR");
    let out_dir = format!("{base}/target/test_output");
    std::fs::create_dir_all(&out_dir).unwrap();

    let input_pdf = format!("{base}/tests/fixtures/simple.pdf");
    if !std::path::Path::new(&input_pdf).exists() {
        create_test_pdf(&input_pdf, "Cert Test");
    }

    let cert_path = format!("{base}/tests/fixtures/test_cert.pem");
    let cert = pdfrs::security::load_certificate_pem("test-signer", &cert_path).unwrap();
    let signed_pdf = format!("{out_dir}/cert_signed.pdf");

    let sig = pdfrs::security::DigitalSignature::new("Test Signer")
        .with_reason("Certificate signing test");
    pdfrs::pdf_ops::sign_pdf_with_certificate(&input_pdf, &signed_pdf, &sig, Some(&cert)).unwrap();

    let signatures = pdfrs::pdf_ops::verify_pdf_signature(&signed_pdf).unwrap();
    assert!(!signatures.is_empty());
    assert!(signatures[0].certificate_fingerprint.is_some());
    assert!(signatures[0].certificate_subject.is_some());

    let extracted = pdfrs::pdf_ops::extract_certificates_from_pdf(&signed_pdf).unwrap();
    assert_eq!(extracted.len(), 1);
    assert_eq!(extracted[0].fingerprint_sha256, cert.fingerprint_sha256);

    std::fs::remove_file(&signed_pdf).ok();
}

#[test]
fn test_filtered_image_pdf() {
    std::fs::create_dir_all("tests/output").ok();
    let bmp_path = "tests/output/filter_test.bmp";
    let pdf_path = "tests/output/filter_test.pdf";

    // Minimal 2x2 24-bit BMP (BGR bottom-up, 4-byte row padding)
    let mut bmp = Vec::new();
    bmp.extend_from_slice(b"BM");
    let file_size: u32 = 54 + 16;
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&[0, 0, 0, 0]);
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&2i32.to_le_bytes());
    bmp.extend_from_slice(&2i32.to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&24u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&16u32.to_le_bytes());
    bmp.extend_from_slice(&[0u8; 16]);
    bmp.extend_from_slice(&[0, 0, 255, 0, 255, 0, 0, 0]);
    bmp.extend_from_slice(&[255, 0, 0, 100, 100, 100, 0, 0]);
    std::fs::write(bmp_path, &bmp).unwrap();

    let filters = [
        pdfrs::image::ImageFilter::Grayscale,
        pdfrs::image::ImageFilter::Brightness(10),
    ];
    pdfrs::image::create_filtered_image_pdf(bmp_path, pdf_path, &filters, 200.0, 200.0).unwrap();

    assert!(std::path::Path::new(pdf_path).exists());
    let validation = pdfrs::pdf::validate_pdf_bytes(&std::fs::read(pdf_path).unwrap());
    assert!(
        validation.valid,
        "Filtered image PDF should be valid: {:?}",
        validation.errors
    );

    std::fs::remove_file(bmp_path).ok();
    std::fs::remove_file(pdf_path).ok();
}

#[test]
fn test_vector_graphics_demo_pdf() {
    std::fs::create_dir_all("tests/output").ok();
    let path = "tests/output/vector_demo.pdf";
    pdfrs::vector::demo_canvas()
        .write_pdf(path, pdfrs::pdf_generator::PageLayout::portrait())
        .unwrap();

    let bytes = std::fs::read(path).unwrap();
    let validation = pdfrs::pdf::validate_pdf_bytes(&bytes);
    assert!(validation.valid, "{:?}", validation.errors);

    let content = String::from_utf8_lossy(&bytes);
    assert!(content.contains(" re\n") || content.contains(" re"));
    assert!(content.contains(" c\n") || content.contains(" c"));
    assert!(content.contains(" m\n") || content.contains(" m"));

    std::fs::remove_file(path).ok();
}

#[test]
fn test_svg_path_pdf_integration() {
    std::fs::create_dir_all("tests/output").ok();
    let path = "tests/output/svg_path.pdf";
    let svg = r#"<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
  <path d="M40 160 L100 40 L160 160 Z" fill="none" stroke="black"/>
</svg>"#;
    let svg_path = "tests/output/triangle.svg";
    std::fs::write(svg_path, svg).unwrap();

    pdfrs::vector::svg_file_to_pdf(
        svg_path,
        path,
        pdfrs::pdf_generator::PageLayout::portrait(),
        Some(pdfrs::pdf_generator::Color::black()),
        Some(pdfrs::pdf_generator::Color::rgb(0.9, 0.95, 1.0)),
        2.0,
    )
    .unwrap();

    let bytes = std::fs::read(path).unwrap();
    let validation = pdfrs::pdf::validate_pdf_bytes(&bytes);
    assert!(validation.valid, "{:?}", validation.errors);

    std::fs::remove_file(path).ok();
    std::fs::remove_file(svg_path).ok();
}

#[test]
fn test_rtl_hebrew_pdf() {
    let elements = vec![
        pdfrs::elements::Element::Heading {
            level: 1,
            text: "שלום עולם".to_string(),
        },
        pdfrs::elements::Element::Paragraph {
            text: "זה מסמך בעברית לבדיקת תמיכה ב־RTL.".to_string(),
        },
    ];
    let layout = pdfrs::pdf_generator::PageLayout::portrait().with_rtl(true);
    let bytes =
        pdfrs::pdf_generator::generate_pdf_bytes(&elements, "Helvetica", 12.0, layout).unwrap();
    let validation = pdfrs::pdf::validate_pdf_bytes(&bytes);
    assert!(validation.valid, "{:?}", validation.errors);

    // Visual reorder should put the last Hebrew letter near the start of encoded text
    let prepared = pdfrs::rtl::prepare_for_pdf("אב");
    assert_eq!(prepared, "בא");
}

#[test]
fn test_i18n_localize_validation_spanish() {
    let bad = b"not a pdf";
    let result = pdfrs::pdf::validate_pdf_bytes(bad);
    assert!(!result.valid);
    assert!(!result.errors.is_empty());

    let es = pdfrs::i18n::localize_validation(pdfrs::i18n::Locale::Es, &result);
    assert_eq!(es.errors.len(), result.errors.len());
    // At least the missing-header message should be translated
    assert!(
        es.errors
            .iter()
            .any(|e| e.contains("cabecera") || e.contains("Falta")),
        "expected Spanish error, got {:?}",
        es.errors
    );
    assert_eq!(
        pdfrs::i18n::format_integer(pdfrs::i18n::Locale::De, 1000),
        "1.000"
    );
}

#[test]
fn test_plugin_callouts_and_outlines() {
    let md = r#"# Chapter One

Intro text.

:::note
Remember this
:::

## Section A

More text.
"#;
    let registry = pdfrs::plugin::PluginRegistry::with_defaults();
    let elements = pdfrs::plugin::parse_markdown_with_plugins(md, &registry);
    assert!(
        elements.iter().any(|e| matches!(
            e,
            pdfrs::elements::Element::Paragraph { text } if text.contains("NOTE")
        )),
        "callout should expand to NOTE paragraph, got {:?}",
        elements
    );

    let bytes = pdfrs::pdf_generator::generate_pdf_bytes(
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();
    let validation = pdfrs::pdf::validate_pdf_bytes(&bytes);
    assert!(validation.valid, "{:?}", validation.errors);
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/Outlines"), "expected outline dictionary");
    assert!(text.contains("/Title (Chapter One)") || text.contains("/Title (Chapter One)"));
    assert!(text.contains("/PageMode /UseOutlines"));
}

#[test]
fn test_linearize_web_profile_optimize() {
    let elements = vec![
        pdfrs::elements::Element::Heading {
            level: 1,
            text: "Web Opt".into(),
        },
        pdfrs::elements::Element::Paragraph {
            text: "Body".into(),
        },
    ];
    let bytes = pdfrs::pdf_generator::generate_pdf_bytes(
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();
    assert!(!pdfrs::linearize::is_linearized(&bytes));

    let settings = pdfrs::optimization::OptimizationProfile::web().settings();
    assert!(settings.linearize);
    let optimized = pdfrs::optimization::optimize_pdf_bytes(&bytes, settings).unwrap();
    assert!(pdfrs::linearize::is_linearized(&optimized));
    assert!(pdfrs::pdf::validate_pdf_bytes(&optimized).valid);
}

#[test]
fn test_3d_u3d_annotation_pdf() {
    std::fs::create_dir_all("tests/output").ok();
    let model_path = "tests/output/sample.u3d";
    let pdf_path = "tests/output/embed_3d.pdf";
    // Minimal placeholder bytes (structure test; not a real U3D mesh)
    let u3d = b"U3D\0pdfrs-integration-fixture";
    std::fs::write(model_path, u3d).unwrap();

    let annot = pdfrs::pdf_ops::ThreeDAnnotation {
        x: 72.0,
        y: 180.0,
        width: 360.0,
        height: 280.0,
        contents: "Sample 3D".into(),
        activate_on_open: true,
    };
    pdfrs::pdf_ops::create_pdf_with_3d_annotation(pdf_path, "Embedded U3D", u3d, &annot).unwrap();

    let bytes = std::fs::read(pdf_path).unwrap();
    let validation = pdfrs::pdf::validate_pdf_bytes(&bytes);
    assert!(validation.valid, "{:?}", validation.errors);
    assert!(pdfrs::pdf_ops::pdf_contains_3d_u3d(&bytes));
    assert!(bytes.windows(u3d.len()).any(|w| w == u3d));

    std::fs::remove_file(pdf_path).ok();
    std::fs::remove_file(model_path).ok();
}

// --- Encryption (Standard Security Handler) -------------------------------

fn extract_stream_object(pdf: &[u8], obj_num: u32) -> Option<Vec<u8>> {
    let header = format!("{obj_num} 0 obj");
    let start = pdf
        .windows(header.len())
        .position(|w| w == header.as_bytes())?;
    let kw = pdf[start..].windows(7).position(|w| w == b"stream\n")? + start + 7;
    let end = pdf[kw..].windows(10).position(|w| w == b"\nendstream")? + kw;
    Some(pdf[kw..end].to_vec())
}

fn parse_startxref(pdf: &[u8]) -> Option<usize> {
    let pos = pdf.windows(9).rposition(|w| w == b"startxref")?;
    let tail = &pdf[pos + 9..];
    let digits: Vec<u8> = tail
        .iter()
        .skip_while(|b| b.is_ascii_whitespace())
        .take_while(|b| b.is_ascii_digit())
        .copied()
        .collect();
    std::str::from_utf8(&digits).ok()?.parse().ok()
}

/// Full encryption round-trip for a single algorithm. Splitting the per-algorithm
/// checks into separate `#[test]` functions below lets `cargo test`'s default
/// parallel runner execute them concurrently, cutting wall-time for the
/// previously-serial 41+ second all-algorithms test (mostly AES-256 R6 key
/// derivation in debug mode) to roughly the slowest single case (~16s on this
/// host). Coverage is preserved because each algorithm runs the same
/// checks the serial loop did.
fn round_trip_encrypt_one_algorithm(alg: pdfrs::security::EncryptionAlgorithm) {
    use pdfrs::security::PdfSecurity;

    let elements = vec![pdfrs::elements::Element::Paragraph {
        text: "encrypt me — binary-safe? \u{00e9}\u{4f60}\u{597d}".to_string(),
    }];
    let plain = pdfrs::pdf_generator::generate_pdf_bytes(
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();

    let sec = PdfSecurity::new()
        .with_user_password("user-pw".to_string())
        .with_owner_password("owner-pw".to_string())
        .with_encryption(alg);
    let (protected, materials) =
        pdfrs::pdf_ops::encrypt_pdf_bytes_with_id(&plain, &sec, [9u8; 16]).unwrap();

    // Structure: trailer references /Encrypt, fresh /ID, proper EOF chain.
    let text = String::from_utf8_lossy(&protected);
    assert!(text.contains("/Encrypt"), "{alg:?}");
    assert!(text.contains("/ID [<"), "{alg:?}");
    assert!(protected.ends_with(b"%%EOF\n"), "{alg:?}");
    let sx = parse_startxref(&protected).expect("startxref");
    assert!(
        protected[sx..].starts_with(b"xref"),
        "{alg:?}: startxref must point at the xref table"
    );

    // The structure still loads in our own parser.
    let doc = PdfDocument::load_from_bytes(&protected).unwrap();
    assert!(!doc.objects.is_empty(), "{alg:?}");

    // Stream data is actually encrypted and decrypts back exactly.
    let orig = PdfDocument::load_from_bytes(&plain).unwrap();
    let mut checked = 0;
    for (num, obj) in orig.objects.iter() {
        if let pdfrs::pdf::PdfObject::Stream { data, .. } = obj {
            let enc = extract_stream_object(&protected, *num)
                .unwrap_or_else(|| panic!("{alg:?}: stream object {num} missing"));
            assert_ne!(enc, *data, "{alg:?}: stream {num} not encrypted");
            let dec = sec
                .decrypt_data(&enc, &materials.file_key, *num, 0)
                .unwrap();
            assert_eq!(dec, *data, "{alg:?}: stream {num} roundtrip");
            checked += 1;
        }
    }
    assert!(checked >= 2, "{alg:?}: expected multiple streams");
}

#[test]
fn test_encrypt_pdf_bytes_roundtrip_rc4_40() {
    use pdfrs::security::EncryptionAlgorithm;
    round_trip_encrypt_one_algorithm(EncryptionAlgorithm::Rc4_40);
}

#[test]
fn test_encrypt_pdf_bytes_roundtrip_rc4_128() {
    use pdfrs::security::EncryptionAlgorithm;
    round_trip_encrypt_one_algorithm(EncryptionAlgorithm::Rc4_128);
}

#[test]
fn test_encrypt_pdf_bytes_roundtrip_aes_128() {
    use pdfrs::security::EncryptionAlgorithm;
    round_trip_encrypt_one_algorithm(EncryptionAlgorithm::Aes128);
}

#[test]
fn test_encrypt_pdf_bytes_roundtrip_aes_256() {
    use pdfrs::security::EncryptionAlgorithm;
    round_trip_encrypt_one_algorithm(EncryptionAlgorithm::Aes256);
}

#[test]
fn test_encrypt_pdf_bytes_expands_object_and_xref_streams() {
    use std::io::Write;

    let first_body = b"<< /Type /Catalog >>";
    let second_body = b"<< /Type /Pages /Count 0 >>";
    let header = format!("2 0 3 {} ", first_body.len());
    let mut object_stream_data = header.into_bytes();
    object_stream_data.extend_from_slice(first_body);
    object_stream_data.extend_from_slice(second_body);
    let mut compressed =
        flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    compressed.write_all(&object_stream_data).unwrap();
    let compressed = compressed.finish().unwrap();
    let first = object_stream_data
        .iter()
        .position(|byte| *byte == b'<')
        .unwrap();
    let mut doc = format!(
        "%PDF-1.5\n1 0 obj\n<< /Type /ObjStm /N 2 /First {} /Length {} >>\nstream\n",
        first,
        compressed.len()
    )
    .into_bytes();
    doc.extend_from_slice(&compressed);
    doc.extend_from_slice(b"\nendstream\nendobj\n5 0 obj\n<< /Type /XRef /Size 6 /W [1 4 2] /Root 2 0 R /Length 0 >>\nstream\n\nendstream\nendobj\nstartxref\n0\n%%EOF\n");
    let sec = pdfrs::security::PdfSecurity::new().with_user_password("x".to_string());
    let encrypted = pdfrs::pdf_ops::encrypt_pdf_bytes(&doc, &sec).unwrap();
    let text = String::from_utf8_lossy(&encrypted);
    assert!(text.contains("2 0 obj"));
    assert!(text.contains("3 0 obj"));
    assert!(!text.contains("/ObjStm"));
    assert!(!text.contains("/Type /XRef"));
    assert!(pdfrs::pdf::PdfDocument::load_from_bytes(&encrypted).is_ok());
}

#[test]
fn test_encrypt_pdf_bytes_rejects_malformed_object_stream() {
    let doc = b"%PDF-1.5\n1 0 obj\n<< /Type /ObjStm /N 2 /First 4 /Length 4 >>\nstream\n2 0 \nendstream\nendobj\ntrailer\n<< /Root 1 0 R /Size 2 >>\nstartxref\n0\n%%EOF\n";
    let sec = pdfrs::security::PdfSecurity::new().with_user_password("x".to_string());
    let error = pdfrs::pdf_ops::encrypt_pdf_bytes(doc, &sec).unwrap_err();
    assert!(
        matches!(error, pdfrs::PdfError::Parse(ref message) if message.contains("incomplete header")),
        "unexpected error: {error}"
    );
}

#[test]
fn test_encrypt_pdf_bytes_non_deterministic() {
    let elements = vec![pdfrs::elements::Element::Paragraph {
        text: "same input".to_string(),
    }];
    let plain = pdfrs::pdf_generator::generate_pdf_bytes(
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap();
    let sec = pdfrs::security::PdfSecurity::new()
        .with_user_password("pw".to_string())
        .with_encryption(pdfrs::security::EncryptionAlgorithm::Aes256);
    let a = pdfrs::pdf_ops::encrypt_pdf_bytes(&plain, &sec).unwrap();
    let b = pdfrs::pdf_ops::encrypt_pdf_bytes(&plain, &sec).unwrap();
    assert_ne!(a, b, "encryption output must vary between runs");
}

#[test]
fn test_sign_pdf_incremental_offsets() {
    std::fs::create_dir_all("tests/output").ok();
    let input = "tests/output/sign_in.pdf";
    let output = "tests/output/sign_out.pdf";
    create_test_pdf(input, "Sign Me");

    let sig = pdfrs::security::DigitalSignature::new("Verifier");
    pdfrs::pdf_ops::sign_pdf(input, output, &sig).unwrap();

    let signed = std::fs::read(output).unwrap();
    // The incremental update must parse: original body intact, new trailer valid.
    let doc = PdfDocument::load_from_bytes(&signed).unwrap();
    assert!(!doc.objects.is_empty());
    assert!(signed.ends_with(b"%%EOF\n"));
    // ByteRange must not be all zeros (spliced with real values).
    let text = String::from_utf8_lossy(&signed);
    assert!(text.contains("/AcroForm"));
    assert!(!text.contains("[0 0000000000 0000000000 0000000000]"));

    std::fs::remove_file(input).ok();
    std::fs::remove_file(output).ok();
}
