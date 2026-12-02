#[path = "../../../tests/visual/mod.rs"]
mod visual;

use std::fs;

use sivgo_dom::parse_svg;
use sivgo_render::render_document_to_pixmap;

const WIDTH: u32 = 200;
const HEIGHT: u32 = 200;

/// Expected sRGB colors derived from the committed SVGs, sampled away
/// from antialiased boundaries. Allow one quantization step for blending.
fn check_reference_pixels(name: &str, image: &[u8]) {
    const WHITE: [u8; 3] = [255; 3];
    let samples: &[(usize, usize, [u8; 3])] = match name {
        "rect_basic.svg" => &[
            (100, 80, [0x33, 0x66, 0xcc]),
            (20, 80, [0x00, 0x1a, 0x33]),
            (100, 150, WHITE),
        ],
        "circle_ellipse.svg" => &[
            (60, 80, [255, 0, 0]),
            (140, 120, [77, 166, 77]), // 70% CSS green over white.
            (10, 80, WHITE),
        ],
        "clip_path.svg" => &[
            (100, 100, [255, 165, 0]),
            (145, 100, [255, 165, 0]),
            (45, 45, WHITE), // Within the rectangle, outside its circular clip.
        ],
        "opacity_group.svg" => &[
            (50, 50, [0, 0, 255]),
            (65, 65, [128, 0, 127]),     // Red group over blue.
            (110, 110, [128, 128, 127]), // Yellow covers red before group compositing.
        ],
        "transform_rotate.svg" => &[
            (100, 80, [0, 128, 128]),
            (65, 43, [0, 128, 128]), // Covered only after rotation around (100,80).
            (55, 105, WHITE),        // Covered only before rotation.
        ],
        "path_cubic.svg" => &[
            (100, 52, [128, 0, 128]), // Cubic at t = 0.5 yields (100, 52.5).
            (100, 100, WHITE),        // The open path has no fill.
        ],
        "gradient_linear.svg" => &[
            (59, 100, [192, 0, 63]), // Pixel centers lie at 39.5/160 and 119.5/160.
            (139, 100, [65, 0, 190]),
            (139, 30, WHITE),
        ],
        "gradient_radial.svg" => &[
            // 39.5 pixels from the white center in an 80-pixel radius to navy.
            (139, 100, [129, 129, 192]),
            (180, 100, WHITE),
        ],
        _ => return,
    };
    for &(x, y, expected) in samples {
        let offset = (y * WIDTH as usize + x) * 4;
        let actual = &image[offset..offset + 4];
        assert!(
            actual[3] == 255
                && actual[..3]
                    .iter()
                    .zip(expected)
                    .all(|(a, e)| a.abs_diff(e) <= 1),
            "{name} at ({x},{y}): expected opaque {expected:?}, got {actual:?}"
        );
    }
}

#[test]
fn visual_corpus_parses_renders_and_is_deterministic() {
    assert!(visual::examples_dir().is_dir());

    let corpus_dir = visual::corpus_dir();
    let mut fixtures = fs::read_dir(&corpus_dir)
        .expect("visual corpus directory should be readable")
        .map(|entry| {
            entry
                .expect("visual corpus entry should be readable")
                .path()
        })
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .collect::<Vec<_>>();
    fixtures.sort();

    assert_eq!(
        fixtures.len(),
        10,
        "all committed corpus fixtures should run"
    );

    for fixture in fixtures {
        let name = fixture
            .file_name()
            .expect("fixture should have a file name")
            .to_string_lossy();
        let svg = fs::read_to_string(&fixture)
            .unwrap_or_else(|error| panic!("failed to read {name}: {error}"));
        let document =
            parse_svg(&svg).unwrap_or_else(|error| panic!("failed to parse {name}: {error}"));

        let actual = render_document_to_pixmap(&document, WIDTH, HEIGHT);
        check_reference_pixels(&name, &actual);
        let repeated = render_document_to_pixmap(&document, WIDTH, HEIGHT);
        let comparison = visual::compare_pixels(&actual, &repeated, WIDTH, HEIGHT, 0);

        assert!(
            comparison.is_match(0.0),
            "{name} rendered nondeterministically: {comparison:?}"
        );
        assert_eq!(comparison.max_diff, 0, "{name} changed between renders");
        assert_eq!(comparison.diff_pixel_count, 0);
        assert_eq!(comparison.total_pixels, (WIDTH * HEIGHT) as usize);

        let non_white_pixels = actual
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[..3] != [255, 255, 255])
            .count();
        assert!(
            non_white_pixels > 0,
            "{name} should render visible content instead of a blank canvas"
        );
    }

    // Keep this location part of the compiled contract even before the first
    // platform-specific reference set is committed.
    assert!(visual::reference_dir().ends_with("references"));
}
