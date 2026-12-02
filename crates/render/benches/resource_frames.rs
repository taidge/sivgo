//! Measure complete 100×100 frames with one symbol and one paint-server
//! lookup per tile. Run with cargo bench -p sivgo-render --bench resource_frames.
use std::{fmt::Write, hint::black_box, time::Instant};

use sivgo_dom::{parse_svg, SvgDocument};
use sivgo_render::render_document_to_pixmap;

fn document(tiles: usize) -> SvgDocument {
    let mut svg = String::from(r#"<svg width="100" height="100"><defs>"#);
    for (id, color) in [("a", "red"), ("b", "blue")] {
        write!(svg, r#"<linearGradient id="{id}"><stop stop-color="{color}"/><stop offset="1" stop-color="{color}"/></linearGradient>"#).unwrap();
    }
    for i in 0..tiles {
        let paint = if i % 2 == 0 { "a" } else { "b" };
        write!(
            svg,
            r#"<rect id="tile{i}" width="1" height="1" fill="url(#{paint})"/>"#
        )
        .unwrap();
    }
    svg.push_str("</defs>");
    for i in 0..tiles {
        write!(
            svg,
            r##"<use href="#tile{i}" x="{}" y="{}"/>"##,
            i % 100,
            i / 100
        )
        .unwrap();
    }
    svg.push_str("</svg>");
    parse_svg(&svg).unwrap()
}

fn main() {
    for tiles in [1000, 5000, 10000] {
        let doc = document(tiles);
        let reference = render_document_to_pixmap(&doc, 100, 100);
        assert_eq!(&reference[..8], &[255, 0, 0, 255, 0, 0, 255, 255]);
        let mut elapsed = Vec::new();
        for _ in 0..5 {
            let start = Instant::now();
            let pixels = render_document_to_pixmap(black_box(&doc), 100, 100);
            elapsed.push(start.elapsed());
            assert_eq!(pixels, reference);
        }
        elapsed.sort();
        println!(
            "{tiles:5} tiles, median full frame {:.2} ms",
            elapsed[2].as_secs_f64() * 1000.0
        );
    }
}
