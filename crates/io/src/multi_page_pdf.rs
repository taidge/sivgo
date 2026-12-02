//! Multi-page PDF export (17.6.4).
//!
//! Provides a standalone multi-page PDF exporter that takes raw SVG content
//! strings per page and writes a valid PDF file. Unlike the document-level
//! `export_pdf_multipage`, this works with arbitrary SVG content strings and
//! supports per-page dimensions.

use std::path::Path;

use crate::pdf::{fmt_f64, pdf_escape_string, render_content_stream, PdfWriter};

/// Metadata embedded in the PDF Info dictionary.
#[derive(Debug, Clone)]
pub struct PdfMetadata {
    /// Optional document title.
    pub title: Option<String>,
    /// Optional document author.
    pub author: Option<String>,
    /// Creator application name.
    pub creator: String,
}

impl Default for PdfMetadata {
    fn default() -> Self {
        Self {
            title: None,
            author: None,
            creator: "Sivgo".to_string(),
        }
    }
}

/// A single page in the multi-page PDF.
#[derive(Debug, Clone)]
pub struct PdfPage {
    /// SVG content for this page (raw SVG markup).
    pub content_svg: String,
    /// Page width in points (1 pt = 1/72 inch).
    pub width: f64,
    /// Page height in points.
    pub height: f64,
    /// 1-based page number.
    pub page_number: usize,
}

/// Multi-page PDF exporter.
///
/// Accumulates pages and metadata, then writes them all into a single PDF.
#[derive(Debug, Clone)]
pub struct MultiPagePdfExporter {
    /// The pages to export.
    pub pages: Vec<PdfPage>,
    /// PDF metadata.
    pub metadata: PdfMetadata,
}

impl MultiPagePdfExporter {
    /// Create a new exporter with no pages and default metadata.
    pub fn new() -> Self {
        Self {
            pages: Vec::new(),
            metadata: PdfMetadata::default(),
        }
    }

    /// Add a page with the given SVG content and dimensions.
    pub fn add_page(&mut self, content_svg: String, width: f64, height: f64) {
        let page_number = self.pages.len() + 1;
        self.pages.push(PdfPage {
            content_svg,
            width,
            height,
            page_number,
        });
    }

    /// Export the accumulated pages to a PDF file at the given `path`.
    ///
    /// Each page's SVG is converted to drawing operators in the
    /// corresponding PDF page object. Returns an error if the file cannot
    /// be written.
    pub fn export(&self, path: &Path) -> Result<(), std::io::Error> {
        let bytes = self.render_pdf();
        std::fs::write(path, bytes)
    }

    /// Render the PDF to an in-memory byte vector.
    pub fn render_pdf(&self) -> Vec<u8> {
        if self.pages.is_empty() {
            return self.render_empty_pdf();
        }

        let mut w = PdfWriter::new();
        let num_pages = self.pages.len();

        let catalog_obj = w.reserve_obj();
        let pages_obj = w.reserve_obj();

        // Reserve page objects.
        let page_objs: Vec<u32> = (0..num_pages).map(|_| w.reserve_obj()).collect();

        // Write content streams and page objects.
        for (i, page) in self.pages.iter().enumerate() {
            let stream_content = match sivgo_dom::parse_svg(&page.content_svg) {
                Ok(doc) => render_content_stream(&doc, page.width, page.height),
                Err(_) => format!("% Page {} (SVG parse error)\n", page.page_number),
            };
            let stream_bytes = stream_content.as_bytes();

            let stream_obj = w.begin_obj();
            let stream_dict = format!("<< /Length {} >>\nstream\n", stream_bytes.len());
            w.write_raw(stream_dict.as_bytes());
            w.write_raw(stream_bytes);
            w.write_raw(b"\nendstream\n");
            w.end_obj();

            w.begin_reserved_obj(page_objs[i]);
            let page_dict = format!(
                "<< /Type /Page /Parent {pages_obj} 0 R /MediaBox [0 0 {} {}] /Contents {stream_obj} 0 R >>\n",
                fmt_f64(page.width),
                fmt_f64(page.height),
            );
            w.write_raw(page_dict.as_bytes());
            w.end_obj();
        }

        // Pages object.
        w.begin_reserved_obj(pages_obj);
        let kids: Vec<String> = page_objs.iter().map(|n| format!("{n} 0 R")).collect();
        let pages_dict = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>\n",
            kids.join(" "),
            num_pages
        );
        w.write_raw(pages_dict.as_bytes());
        w.end_obj();

        // Info dictionary.
        let info_obj = {
            let obj = w.begin_obj();
            let mut info = String::from("<< ");
            if let Some(ref title) = self.metadata.title {
                info.push_str(&format!("/Title ({}) ", pdf_escape_string(title)));
            }
            if let Some(ref author) = self.metadata.author {
                info.push_str(&format!("/Author ({}) ", pdf_escape_string(author)));
            }
            info.push_str(&format!(
                "/Creator ({}) ",
                pdf_escape_string(&self.metadata.creator)
            ));
            info.push_str(">>\n");
            w.write_raw(info.as_bytes());
            w.end_obj();
            Some(obj)
        };

        // Catalog.
        w.begin_reserved_obj(catalog_obj);
        let catalog = format!("<< /Type /Catalog /Pages {pages_obj} 0 R >>\n");
        w.write_raw(catalog.as_bytes());
        w.end_obj();

        w.finish(catalog_obj, info_obj)
    }

    /// Render an empty single-page PDF (used when there are no pages).
    fn render_empty_pdf(&self) -> Vec<u8> {
        let mut w = PdfWriter::new();
        let catalog_obj = w.reserve_obj();
        let pages_obj = w.reserve_obj();
        let page_obj = w.reserve_obj();

        // Empty content stream.
        let stream_obj = w.begin_obj();
        w.write_raw(b"<< /Length 0 >>\nstream\n\nendstream\n");
        w.end_obj();

        w.begin_reserved_obj(page_obj);
        let page_dict = format!(
            "<< /Type /Page /Parent {pages_obj} 0 R /MediaBox [0 0 595 842] /Contents {stream_obj} 0 R >>\n"
        );
        w.write_raw(page_dict.as_bytes());
        w.end_obj();

        w.begin_reserved_obj(pages_obj);
        let pages_dict = format!("<< /Type /Pages /Kids [{page_obj} 0 R] /Count 1 >>\n");
        w.write_raw(pages_dict.as_bytes());
        w.end_obj();

        w.begin_reserved_obj(catalog_obj);
        let catalog = format!("<< /Type /Catalog /Pages {pages_obj} 0 R >>\n");
        w.write_raw(catalog.as_bytes());
        w.end_obj();

        w.finish(catalog_obj, None)
    }
}

impl Default for MultiPagePdfExporter {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect x="10" y="10" width="80" height="80" fill="red"/>
    </svg>"#;

    #[test]
    fn new_exporter_has_no_pages() {
        let exp = MultiPagePdfExporter::new();
        assert!(exp.pages.is_empty());
        assert_eq!(exp.metadata.creator, "Sivgo");
    }

    #[test]
    fn add_page_increments_count() {
        let mut exp = MultiPagePdfExporter::new();
        exp.add_page(SIMPLE_SVG.to_string(), 595.0, 842.0);
        assert_eq!(exp.pages.len(), 1);
        assert_eq!(exp.pages[0].page_number, 1);

        exp.add_page(SIMPLE_SVG.to_string(), 595.0, 842.0);
        assert_eq!(exp.pages.len(), 2);
        assert_eq!(exp.pages[1].page_number, 2);
    }

    #[test]
    fn render_empty_produces_valid_pdf() {
        let exp = MultiPagePdfExporter::new();
        let pdf = exp.render_pdf();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        let tail = String::from_utf8_lossy(&pdf[pdf.len().saturating_sub(20)..]);
        assert!(tail.contains("%%EOF"));
    }

    #[test]
    fn render_single_page_pdf() {
        let mut exp = MultiPagePdfExporter::new();
        exp.add_page(SIMPLE_SVG.to_string(), 595.0, 842.0);
        exp.metadata.title = Some("Test Title".to_string());

        let pdf = exp.render_pdf();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 1"));
        assert!(text.contains("/Title (Test Title)"));
        assert!(text.contains("/Creator (Sivgo)"));
    }

    #[test]
    fn render_multi_page_pdf() {
        let mut exp = MultiPagePdfExporter::new();
        exp.add_page(SIMPLE_SVG.to_string(), 595.0, 842.0);
        exp.add_page(SIMPLE_SVG.to_string(), 612.0, 792.0);
        exp.add_page(SIMPLE_SVG.to_string(), 595.0, 842.0);

        let pdf = exp.render_pdf();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 3"));
        assert!(pdf.starts_with(b"%PDF-1.4"));
    }

    fn offset_pages() -> MultiPagePdfExporter {
        let mut pages = MultiPagePdfExporter::new();
        for (origin, width) in [(0, 20), (20, 40)] {
            let svg = format!(
                r#"<svg viewBox="{origin} 10 20 20">
                <rect x="0" y="10" width="20" height="20" fill="red"/>
                <rect x="20" y="10" width="20" height="20" fill="blue"/>
                <rect x="18" y="20" width="4" height="3" fill="lime"/>
            </svg>"#
            );
            pages.add_page(svg, width as f64, width as f64);
        }
        pages
    }

    #[test]
    fn pages_apply_distinct_viewbox_origins_scales_and_clips() {
        let pdf = offset_pages().render_pdf();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("0 0 20 20 re W n\n1 0 0 1 0 -10 cm"));
        assert!(text.contains("0 0 40 40 re W n\n2 0 0 2 -40 -20 cm"));
    }

    #[test]
    #[ignore = "independent raster comparison requires Poppler pdftoppm"]
    fn offset_pdf_pages_match_reference_pixels_with_poppler() {
        let directory = tempfile::tempdir().unwrap();
        let pdf = directory.path().join("pages.pdf");
        offset_pages().export(&pdf).unwrap();
        let status = std::process::Command::new("pdftoppm")
            .args(["-r", "72", "-png"])
            .arg(pdf)
            .arg(directory.path().join("page"))
            .status()
            .unwrap();
        assert!(status.success());
        let first = image::open(directory.path().join("page-1.png"))
            .unwrap()
            .to_rgb8();
        let second = image::open(directory.path().join("page-2.png"))
            .unwrap()
            .to_rgb8();
        assert_eq!(first.dimensions(), (20, 20));
        assert_eq!(second.dimensions(), (40, 40));
        assert_eq!(first.get_pixel(5, 5).0, [255, 0, 0]);
        assert_eq!(second.get_pixel(10, 10).0, [0, 0, 255]);
        assert_eq!(first.get_pixel(19, 11).0, [0, 255, 0]);
        assert_eq!(second.get_pixel(1, 22).0, [0, 255, 0]);
    }

    #[test]
    fn render_with_metadata() {
        let mut exp = MultiPagePdfExporter::new();
        exp.add_page(SIMPLE_SVG.to_string(), 595.0, 842.0);
        exp.metadata.title = Some("My Document".to_string());
        exp.metadata.author = Some("Test Author".to_string());
        exp.metadata.creator = "Sivgo Test".to_string();

        let pdf = exp.render_pdf();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Title (My Document)"));
        assert!(text.contains("/Author (Test Author)"));
        assert!(text.contains("/Creator (Sivgo Test)"));
    }

    #[test]
    fn export_to_file() {
        let mut exp = MultiPagePdfExporter::new();
        exp.add_page(SIMPLE_SVG.to_string(), 595.0, 842.0);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test_output.pdf");
        exp.export(&path).unwrap();

        assert!(path.exists());
        let contents = std::fs::read(&path).unwrap();
        assert!(contents.starts_with(b"%PDF-1.4"));
    }

    #[test]
    fn per_page_dimensions() {
        let mut exp = MultiPagePdfExporter::new();
        exp.add_page(SIMPLE_SVG.to_string(), 400.0, 300.0);
        exp.add_page(SIMPLE_SVG.to_string(), 800.0, 600.0);

        let pdf = exp.render_pdf();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("400 300"), "first page dimensions");
        assert!(text.contains("800 600"), "second page dimensions");
    }

    #[test]
    fn invalid_svg_produces_fallback_stream() {
        let mut exp = MultiPagePdfExporter::new();
        exp.add_page("not valid svg at all".to_string(), 595.0, 842.0);

        let pdf = exp.render_pdf();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        // Should still produce a valid PDF structure.
        let tail = String::from_utf8_lossy(&pdf[pdf.len().saturating_sub(20)..]);
        assert!(tail.contains("%%EOF"));
    }

    #[test]
    fn default_metadata() {
        let meta = PdfMetadata::default();
        assert!(meta.title.is_none());
        assert!(meta.author.is_none());
        assert_eq!(meta.creator, "Sivgo");
    }

    #[test]
    fn pdf_escape_special_chars() {
        assert_eq!(pdf_escape_string("hello"), "hello");
        assert_eq!(pdf_escape_string("a(b)c"), "a\\(b\\)c");
        assert_eq!(pdf_escape_string("a\\b"), "a\\\\b");
    }
}
