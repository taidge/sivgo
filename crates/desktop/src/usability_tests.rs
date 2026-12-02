use super::*;

#[test]
fn new_drawings_do_not_inherit_private_document_metadata_or_legacy_settings() {
    let mut first = EditorEngine::new(300.0, 200.0);
    first.set_document_title("Project A");
    first.set_document_metadata("Private attribution");
    first.set_document_description("Client notes");
    let defaults = DocumentDefaults::from_engine(&first);
    let mut legacy = serde_json::to_value(defaults).unwrap();
    legacy["title"] = "Old title".into();
    legacy["author"] = "Old author".into();
    legacy["description"] = "Old description".into();
    let defaults = serde_json::from_value(legacy).unwrap();
    let mut next = EditorEngine::new(1.0, 1.0);
    apply_document_defaults_to_engine(&mut next, &defaults);
    assert_eq!(next.document_size(), (300.0, 200.0));
    for tag in ["title", "metadata", "desc"] {
        assert_eq!(root_text(&next, tag), "");
    }
}

#[test]
fn appearance_preferences_remount_toolbar_with_matching_colors_and_icon_size() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    app.mount(editor_app(state)).unwrap();
    app.settle(16).unwrap();
    let style = || {
        let tree = app.tree();
        tree.node(find_button(&app, "Rectangle (R)"))
            .unwrap()
            .descriptor
            .view()
            .style
            .clone()
    };
    let previous = style();
    {
        let mut preferences = state.preferences_state.write();
        preferences.theme = "Light".into();
        preferences.icon_size = "Large".into();
    }
    app.settle(16).unwrap();
    let large = style();
    assert_ne!(previous.background, large.background);
    assert_eq!(large.width, Some(UiLength::Px(40.0)));
    state.preferences_state.write().theme = "System".into();
    handle_native_input(state, NativeInput::SystemTheme(false));
    app.settle(16).unwrap();
    assert_eq!(style().background, previous.background);
}

#[test]
fn unavailable_tool_controls_are_disabled_in_the_desktop_widget_tree() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    app.mount(editor_app(state)).unwrap();
    for (tool, label) in [
        (ToolId::Node, "Smooth handles"),
        (ToolId::Gradient, "Add stop"),
    ] {
        state.engine.write().tools.switch_to(tool);
        state.active_tool.set(tool);
        app.settle(16).unwrap();
        let id = find_button(&app, label);
        assert!(
            matches!(app.tree().node(id).unwrap().descriptor.view().props,
            glory::render::Props::Button(button) if !button.enabled)
        );
    }
}

#[test]
fn selected_anchor_and_gradient_stop_buttons_edit_the_drawing_and_undo() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    state.engine.write().load_document(
        sivgo_dom::parse_svg(
            r#"<svg width="80" height="80"><path id="p" d="M0,0 L20,20 L50,0"/></svg>"#,
        )
        .unwrap(),
    );
    let path = state.engine.peek().document.find_by_xml_id("p").unwrap();
    let mouse = |x, y| sivgo_core::MouseEvent {
        x,
        y,
        button: sivgo_core::MouseButton::Left,
        modifiers: Default::default(),
    };
    {
        let mut engine = state.engine.write();
        engine.select_node(path);
        engine.tools.switch_to(ToolId::Node);
        engine.on_mouse_down(mouse(20., 20.));
        engine.on_mouse_up(mouse(20., 20.));
    }
    state.active_tool.set(ToolId::Node);
    app.mount(editor_app(state)).unwrap();
    let activate = |label: &str| {
        app.settle(16).unwrap();
        assert!(
            app.dispatch(find_button(&app, label), UiEvent::Activate)
                .unwrap(),
            "{label}"
        );
        app.settle(16).unwrap();
    };
    let snapshot = || sivgo_dom::serialize_svg(&state.engine.peek().document);
    let original = snapshot();
    activate("Curve segment");
    let curve = snapshot();
    assert_ne!(curve, original);
    activate("Line segment");
    assert_eq!(snapshot(), original);
    activate("Smooth handles");
    assert_ne!(snapshot(), original);
    activate("Undo");
    assert_eq!(snapshot(), original);

    state.active_tool.set(ToolId::Gradient);
    state.engine.write().tools.switch_to(ToolId::Gradient);
    activate("Radial gradient");
    {
        let mut engine = state.engine.write();
        engine.on_mouse_down(mouse(10., 10.));
        engine.on_mouse_up(mouse(40., 10.));
    }
    bump_render(state.render_version);
    let two_stops = snapshot();
    assert!(two_stops.contains("<radialGradient"));
    activate("Add stop");
    let three_stops = snapshot();
    assert_eq!(three_stops.matches("<stop").count(), 3);
    activate("Remove stop");
    assert_eq!(snapshot(), two_stops);
    activate("Undo");
    assert_eq!(snapshot(), three_stops);
    activate("Undo");
    assert_eq!(snapshot(), two_stops);
}

#[test]
fn ungroup_explains_why_a_composited_group_was_retained() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    let mut engine = state.engine.write();
    engine.load_document(
        sivgo_dom::parse_svg(
            r#"<svg><g id="group" opacity=".5"><rect width="10" height="10"/></g></svg>"#,
        )
        .unwrap(),
    );
    let group = engine.document.find_by_xml_id("group").unwrap();
    engine.select_node(group);
    drop(engine);
    state.action("object.ungroup");
    assert!(state.engine.peek().document.get_node(group).is_some());
    assert!(state
        .canvas_tool_feedback
        .peek()
        .is_some_and(|message| message.contains("Group retained")));
}

#[test]
fn metadata_is_not_an_editable_layer_or_object() {
    let mut engine = EditorEngine::new(800.0, 600.0);
    engine.load_document(sivgo_dom::parse_svg(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"><title>Drawing</title><desc>Notes</desc><metadata>Author</metadata><sodipodi:namedview pagecolor="#fff"/><defs><linearGradient id="paint"/></defs><rect id="shape" width="20" height="30"/></svg>"##).unwrap());
    let layers = build_layer_entries(&engine);
    let objects = object_tree_entries(&engine);
    assert_eq!(layers.len(), 1);
    assert_eq!(objects.len(), 1);
    assert_eq!(layers[0].id, objects[0].id);
}

#[test]
fn saving_a_copy_preserves_original_unsaved_changes() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    let parent = state.engine.peek().document.root().unwrap();
    state.engine.write().execute(Box::new(AddNodeCommand::new(
        parent,
        SvgElement::Rect(Default::default()),
        PresentationAttrs::default(),
        None,
    )));
    assert!(state.engine.peek().is_dirty());
    let path = std::env::temp_dir().join(format!("sivgo-save-copy-{}.svg", NodeId::new()));
    assert!(save_svg_document(state.engine, &path, false));
    assert!(
        state.engine.peek().is_dirty(),
        "export must not mark the original saved"
    );
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("<rect"));
    sivgo_dom::parse_svg(&saved).expect("saved editor document must reopen with its namedview");
    assert!(save_svg_document(state.engine, &path, true));
    assert!(!state.engine.peek().is_dirty());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn inspector_width_reserves_canvas_space_without_losing_user_preference() {
    assert_eq!(effective_inspector_width(1440.0, 520.0), 520.0);
    let width = effective_inspector_width(800.0, 520.0);
    assert!(width <= 428.0);
    assert!(800.0 - LEFT_RAIL_WIDTH - INSPECTOR_RESIZE_HANDLE_WIDTH - width >= 320.0);
    assert_eq!(effective_inspector_width(800.0, 300.0), 300.0);
    assert_eq!(
        effective_inspector_width(800.0, f64::NAN),
        INSPECTOR_WIDTH_DEFAULT
    );
}

#[test]
fn native_escape_cancels_shape_before_pointer_release() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    state.canvas_bounds.revise(|bounds| {
        *bounds = Some(glory::render::Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        })
    });
    state.engine.write().tools.switch_to(ToolId::Rect);
    state.active_tool.set(ToolId::Rect);
    let count = state.engine.peek().document.len();
    let modifiers = keyboard_types::Modifiers::empty();
    handle_native_input(
        state,
        NativeInput::PointerDown {
            x: 50.0,
            y: 50.0,
            button: sivgo_core::MouseButton::Left,
            modifiers,
        },
    );
    handle_native_input(
        state,
        NativeInput::PointerMove {
            x: 150.0,
            y: 150.0,
            button: sivgo_core::MouseButton::Left,
            modifiers,
        },
    );
    handle_native_input(
        state,
        NativeInput::KeyDown {
            key: keyboard_types::Key::Named(keyboard_types::NamedKey::Escape),
            modifiers,
            editable: false,
        },
    );
    handle_native_input(
        state,
        NativeInput::PointerUp {
            x: 150.0,
            y: 150.0,
            button: sivgo_core::MouseButton::Left,
            modifiers,
        },
    );
    assert_eq!(state.engine.peek().document.len(), count);
    assert!(!*state.canvas_pointer_down.peek());
    assert!(state.canvas_drag_preview.peek().is_none());
}

#[test]
fn inspector_colors_follow_svg_defaults_stylesheets_and_inheritance() {
    let mut engine = EditorEngine::new(800.0, 600.0);
    engine.load_document(sivgo_dom::parse_svg(r##"<svg xmlns="http://www.w3.org/2000/svg"><style>.colored { fill: #ff0000; stroke: #00ff00; stroke-width: 3 }</style><rect id="plain" width="10" height="10"/><g class="colored"><rect id="child" width="10" height="10"/><rect id="inline" style="fill: #0000ff" width="10" height="10"/></g></svg>"##).unwrap());
    let plain = engine.document.find_by_xml_id("plain").unwrap();
    engine.selection.select(plain);
    assert_eq!(
        get_selected_fill(&selected_presentation(&engine)),
        ("#000000".into(), false)
    );
    assert_eq!(
        get_selected_stroke(&selected_presentation(&engine)),
        (String::new(), true)
    );
    assert_eq!(
        selected_style_state(&engine, &selected_presentation(&engine)).stroke_paint_type,
        "None"
    );
    let child = engine.document.find_by_xml_id("child").unwrap();
    engine.selection.select(child);
    assert_eq!(
        get_selected_fill(&selected_presentation(&engine)),
        ("#ff0000".into(), false)
    );
    assert_eq!(
        get_selected_stroke(&selected_presentation(&engine)),
        ("#00ff00".into(), false)
    );
    assert_eq!(
        get_selected_stroke_width(&selected_presentation(&engine)),
        3.0
    );
    let inline = engine.document.find_by_xml_id("inline").unwrap();
    engine.selection.select(inline);
    assert_eq!(
        get_selected_fill(&selected_presentation(&engine)),
        ("#0000ff".into(), false)
    );
}

pub(super) fn find_button(app: &glory::App, label: &str) -> glory::render::NodeId {
    let tree = app.tree();
    let mut pending = tree.roots().to_vec();
    while let Some(id) = pending.pop() {
        let node = tree.node(id).unwrap();
        let view = node.descriptor.view();
        if matches!(view.props, glory::render::Props::Button(p) if view.name.as_deref() == Some(label) || p.label == label)
        {
            return id;
        }
        pending.extend(node.children.iter().copied());
    }
    panic!("button not found: {label}");
}

#[test]
fn toolbar_history_actions_track_available_undo_and_redo() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    app.mount(editor_app(state)).unwrap();
    app.settle(16).unwrap();
    let enabled = |label| match app
        .tree()
        .node(find_button(&app, label))
        .unwrap()
        .descriptor
        .view()
        .props
    {
        glory::render::Props::Button(p) => p.enabled,
        _ => unreachable!(),
    };
    assert!(!enabled("Undo"));
    assert!(!enabled("Redo"));
    let parent = state.engine.peek().document.root().unwrap();
    state.engine.write().execute(Box::new(AddNodeCommand::new(
        parent,
        SvgElement::Rect(Default::default()),
        PresentationAttrs::default(),
        None,
    )));
    bump_render(state.render_version);
    app.settle(16).unwrap();
    assert!(enabled("Undo"));
    assert!(!enabled("Redo"));
    app.dispatch(find_button(&app, "Undo"), UiEvent::Activate)
        .unwrap();
    app.settle(16).unwrap();
    assert!(!enabled("Undo"));
    assert!(enabled("Redo"));
}

#[test]
fn compact_shell_keeps_canvas_visible_at_smaller_window_sizes() {
    for (width, height) in [(960, 640), (1440, 900)] {
        let app = glory::apace::shell::WindowApp::new();
        app.renderer().set_viewport(width, height, 1.0).unwrap();
        app.renderer().set_css(&format!("{CSS}\n{HOST_CSS}"));
        let state = AppState::new(app.app().scope(), DesktopContext::new());
        state.window_size.set((f64::from(width), f64::from(height)));
        state.layout_settings.write().inspector_width_px = 520.0;
        app.mount(editor_app(state)).unwrap();
        refresh_canvas_bounds(app.app().scope(), state);
        app.app().settle(16).unwrap();
        let bounds = state.canvas_bounds.get().unwrap();
        assert!(bounds.width >= 280.0, "canvas too narrow: {bounds:?}");
        assert!(bounds.height >= 350.0, "canvas too short: {bounds:?}");
        assert!(
            bounds.y < 180.0,
            "toolbar occupies too much height: {bounds:?}"
        );
        assert!(
            bounds.y + bounds.height <= f64::from(height),
            "canvas outside window: {bounds:?}"
        );
    }
}

#[test]
fn keyboard_text_tool_opens_its_properties_like_the_toolbar() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    assert!(handle_native_input(
        state,
        NativeInput::KeyDown {
            key: keyboard_types::Key::Character("t".into()),
            modifiers: keyboard_types::Modifiers::empty(),
            editable: false,
        }
    ));
    assert_eq!(*state.active_tool.peek(), ToolId::Text);
    assert_eq!(*state.inspector_panel.peek(), InspectorPanel::Text);
}

#[test]
fn canvas_frame_tracks_document_edits_and_reuses_pixels_for_view_changes() {
    let app = glory::App::memory();
    let state = AppState::new(app.scope(), DesktopContext::new());
    state.engine.write().new_document(40.0, 40.0);
    let source = canvas_bitmap(app.scope(), state);
    let writes = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = writes.clone();
    app.scope().effect(move || {
        let _ = source.get();
        seen.set(seen.get() + 1);
    });
    app.settle(16).unwrap();
    let initial_writes = writes.get();
    let empty = source.get();
    for _ in 0..100 {
        state.engine.write().viewport.pan.x += 1.0;
        state.engine.write().tools.switch_to(ToolId::Rect);
        bump_render(state.render_version);
        app.settle(16).unwrap();
    }
    assert_eq!(writes.get(), initial_writes);
    let doc = r#"<svg width="40" height="40"><rect width="20" height="20" fill="red"/></svg>"#;
    state
        .engine
        .write()
        .replace_drawing(sivgo_dom::parse_svg(doc).unwrap());
    bump_render(state.render_version);
    app.settle(16).unwrap();
    let edited = source.get();
    assert_ne!(empty, edited);
    state.engine.write().undo();
    bump_render(state.render_version);
    app.settle(16).unwrap();
    assert_eq!(source.get(), empty);
    state.engine.write().redo();
    bump_render(state.render_version);
    app.settle(16).unwrap();
    assert_eq!(source.get(), edited);
    state.engine.write().new_document(40.0, 40.0);
    bump_render(state.render_version);
    app.settle(16).unwrap();
    assert_eq!(source.get(), empty);
    state
        .engine
        .write()
        .load_document(sivgo_dom::parse_svg(doc).unwrap());
    bump_render(state.render_version);
    app.settle(16).unwrap();
    assert_eq!(source.get(), edited);
}

#[test]
fn distant_shapes_stay_visible_and_selectable_on_both_canvas_axes() {
    use base64::Engine as _;
    for (w, h, x, y, rw, rh) in [
        (8000, 100, 7000, 0, 500, 100),
        (100, 8000, 0, 7000, 100, 500),
    ] {
        let app = glory::App::memory();
        let state = AppState::new(app.scope(), DesktopContext::new());
        let svg = format!(
            r#"<svg width="{w}" height="{h}"><rect id="far" x="{x}" y="{y}" width="{rw}" height="{rh}" fill="red"/></svg>"#
        );
        let doc = sivgo_dom::parse_svg(&svg).unwrap();
        let target = doc.find_by_xml_id("far").unwrap();
        state.engine.write().load_document(doc);
        let source = canvas_bitmap(app.scope(), state);
        app.settle(16).unwrap();

        let uri = source.get();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(uri.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let (bw, bh) = (reader.info().width, reader.info().height);
        assert_eq!(bw.max(bh), 4096);
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        let (cx, cy) = (x + rw / 2, y + rh / 2);
        let index = ((cy * bh / h * bw + cx * bw / w) * 4) as usize;
        assert_eq!(&pixels[index..index + 4], &[255, 0, 0, 255]);

        let mut engine = state.engine.write();
        engine.viewport.zoom = 2.0;
        engine.viewport.pan.x = 100.0 - 2.0 * f64::from(cx);
        engine.viewport.pan.y = 50.0 - 2.0 * f64::from(cy);
        assert_eq!(canvas_hit_id_at(&engine, 100.0, 50.0), Some(target));
    }
}
