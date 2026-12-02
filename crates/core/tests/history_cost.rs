//! Reproduce with `cargo test -p sivgo-core --test history_cost -- --ignored --nocapture --test-threads=1`.
//! The baseline reproduces the former line-height command's two retained document clones.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use sivgo_core::{Command, EditorEngine};
use sivgo_dom::{GroupAttrs, RectAttrs, SvgDocument, SvgElement, TextAttrs};

struct CountingAllocator;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

// SAFETY: each allocation and deallocation is forwarded to System using the
// caller's original pointer/layout. Accounting uses atomics and never allocates.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let bytes = layout.size();
            ALLOCATED.fetch_add(bytes, Ordering::Relaxed);
            PEAK.fetch_max(
                LIVE.fetch_add(bytes, Ordering::Relaxed) + bytes,
                Ordering::Relaxed,
            );
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[derive(Debug)]
struct FullSnapshots(SvgDocument, SvgDocument);

impl Command for FullSnapshots {
    fn execute(&mut self, doc: &mut SvgDocument) {
        *doc = self.1.clone();
    }
    fn undo(&mut self, doc: &mut SvgDocument) {
        *doc = self.0.clone();
    }
    fn description(&self) -> &str {
        "Set text line height (full snapshots)"
    }
}

fn measure(name: &str, count: usize, full_snapshots: bool) {
    let mut engine = EditorEngine::new(1000., 1000.);
    let root = engine.document.root().unwrap();
    for _ in 0..100 {
        let group = engine
            .document
            .add_node(SvgElement::Group(GroupAttrs::default()));
        engine.document.append_child(root, group);
        for _ in 0..100 {
            let rect = engine
                .document
                .add_node(SvgElement::Rect(RectAttrs::default()));
            engine.document.append_child(group, rect);
        }
    }
    let id = engine
        .document
        .add_node(SvgElement::Text(TextAttrs::default()));
    engine.document.append_child(root, id);
    engine.selection.select(id);
    engine.document.clear_events();
    let original = sivgo_dom::serialize_svg(&engine.document);
    let start_live = LIVE.load(Ordering::Relaxed);
    let start_allocated = ALLOCATED.load(Ordering::Relaxed);
    PEAK.store(start_live, Ordering::Relaxed);
    let start = Instant::now();
    for i in 0..count {
        let value = 1.0 + (i + 1) as f64 / 100.0;
        if full_snapshots {
            let mut after = engine.document.clone();
            after
                .get_node_mut(id)
                .unwrap()
                .attributes
                .insert("line-height".into(), value.to_string());
            engine.execute(Box::new(FullSnapshots(engine.document.clone(), after)));
        } else {
            assert!(engine.set_selected_text_line_height(value));
        }
    }
    let elapsed = start.elapsed();
    let retained = LIVE.load(Ordering::Relaxed) - start_live;
    let peak = PEAK.load(Ordering::Relaxed) - start_live;
    let allocated = ALLOCATED.load(Ordering::Relaxed) - start_allocated;
    let edited = sivgo_dom::serialize_svg(&engine.document);
    for _ in 0..count {
        engine.undo();
    }
    assert_eq!(sivgo_dom::serialize_svg(&engine.document), original);
    for _ in 0..count {
        engine.redo();
    }
    assert_eq!(sivgo_dom::serialize_svg(&engine.document), edited);
    println!("{name}: nodes={}, edits={count}, edit_us={}, retained_bytes={retained}, peak_bytes={peak}, allocated_bytes={allocated}", engine.document.len(), elapsed.as_micros());
}

#[test]
#[ignore = "opt-in allocation and timing comparison"]
fn line_height_history_cost() {
    // Limit the old strategy to one edit to bound peak memory, then also
    // exercise the replacement at 100 undo steps on the same document.
    measure("full snapshot", 1, true);
    measure("local command", 1, false);
    measure("local command", 100, false);
}
