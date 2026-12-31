#![allow(non_snake_case)]

use dioxus::events::{FormEvent, KeyboardEvent, PointerEvent, WheelEvent};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use keyboard_types::{Key, Modifiers};
mod analysis;
mod check;
mod draft;
mod editor;
mod export;
mod interchange;
mod library;
mod model;
mod panels;
mod play;
mod rules;
mod twee;
use draft::Draft;
use editor::{DragState, GRID_SIZE, Graph};
use model::*;
use panels::{Player, RuleFields, TweeImport, VariablesPanel};
use std::collections::HashMap;

const CANVAS_EXTENT: f32 = 3600.0;
const NODE_WIDTH: f32 = 240.0;
const NODE_HEIGHT: f32 = 150.0;
const VIEWPORT_WIDTH: f32 = 1280.0;
const VIEWPORT_HEIGHT: f32 = 720.0;

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut nodes = use_signal(Draft::load);
    let mut ui = use_signal(|| {
        let mut state = EditorUiState::default();
        if narrow()
            && let Some(first) = nodes.peek().nodes().first()
        {
            state.pan = Point {
                x: 48. - first.position.x,
                y: 32. - first.position.y,
            };
        }
        state
    });
    let mut last_cursor = use_signal(Point::default);
    let mut show_json = use_signal(|| false);
    let mut import_buffer = use_signal(String::new);

    let mut import_error = use_signal(String::new);
    let mut guide = use_signal(|| None::<Vec<usize>>);
    let mut playing = use_signal(|| false);
    let mut welcome = use_signal(|| nodes.peek().is_new());
    let mut checking = use_signal(|| false);
    use_history_keys(nodes, ui, playing, welcome, checking);
    if *welcome.read() {
        return rsx! {
            style { "{STYLE}" }
            panels::Welcome {
                new_draft: nodes.read().is_new(),
                on_pick: move |pick: Option<usize>| {
                    if let Some(i) = pick {
                        if !nodes.read().is_new()
                            && (!web_sys::window()
                                .is_some_and(|w| {
                                    w.confirm_with_message(
                                            "Replace the current draft with this selection?",
                                        )
                                        .unwrap_or(false)
                                }) || !nodes.read().confirm_replacement())
                        {
                            return;
                        }
                        if i < 3 {
                            nodes.write().edit(|g| *g = library::book(i));
                        } else {
                            nodes.write().fresh();
                        }
                        let mut state = EditorUiState::default();
                        if let Some(first) = nodes.read().nodes().first() {
                            state.pan = Point {
                                x: 40. - first.position.x,
                                y: 32. - first.position.y,
                            };
                        }
                        ui.set(state);
                        import_buffer.set(String::new());
                        import_error.set(String::new());
                    }
                    welcome.set(false);
                },
            }
        };
    }
    let mut snapshot_nodes = nodes.read().nodes().to_vec();
    if *checking.read() {
        return rsx! {
            style { "{STYLE}" }
            panels::Checks {
                nodes: snapshot_nodes,
                on_exit: move |_| checking.set(false),
                on_jump: move |index| {
                    checking.set(false);
                    jump_to_finding(index, nodes, ui);
                },
                on_replay: move |steps| {
                    guide.set(Some(steps));
                    checking.set(false);
                    playing.set(true);
                },
            }
        };
    }
    if *playing.read() {
        return rsx! {
            style { "{STYLE}" }
            Player {
                nodes: snapshot_nodes,
                guide: guide.read().clone(),
                on_exit: move |_| {
                    guide.set(None);
                    playing.set(false);
                },
            }
        };
    }
    let snapshot_ui = ui.read().clone();
    if let Some(drag) = &snapshot_ui.dragging {
        drag.translate(&mut snapshot_nodes, &snapshot_ui.selection);
    }
    let count = snapshot_ui.selection.len();
    let multi = snapshot_ui.multi;
    let can_undo = nodes.read().history.can_undo();
    let can_redo = nodes.read().history.can_redo();
    let status = nodes.read().status;
    let selected_id = snapshot_ui.selection.last().cloned();
    let connecting_snapshot = snapshot_ui.connecting.clone();
    let import_value = import_buffer.read().clone();
    let title_lookup: HashMap<String, String> = snapshot_nodes
        .iter()
        .map(|node| (node.id.clone(), node.title.clone()))
        .collect();
    let search_query = snapshot_ui.search_query.clone();
    let search_results = analysis::search(&snapshot_nodes, &search_query);
    let word_count = analysis::words(&snapshot_nodes);
    let inspector_node = selected_id
        .as_ref()
        .and_then(|selected| snapshot_nodes.iter().find(|n| &n.id == selected))
        .cloned();
    let inspector_panel = if count > 1 {
        rsx! {
            p { class: "placeholder", "Drag any selected card to move all {count}." }
        }
    } else if let Some(node) = inspector_node.clone() {
        let node_id = node.id.clone();
        let title_node_id = node_id.clone();
        let speaker_node_id = node_id.clone();
        let text_node_id = node_id.clone();

        rsx! {
            div { class: "inspector",
                h3 { "Node Properties" }
                if !node.deleted_outputs.is_empty() {
                    button {
                        class: "secondary",
                        onclick: {
                            let id = node_id.clone();
                            move |_| nodes.write().edit(|g| g.update(&id, |n| n.deleted_outputs.clear()))
                        },
                        "Dismiss removed links"
                    }
                }
                for missing in node.outputs.iter().filter(|target| !title_lookup.contains_key(*target)) {
                    button {
                        class: "secondary",
                        onclick: {
                            let id = node_id.clone();
                            let target = missing.clone();
                            move |_| {
                                nodes.write().edit(|g| g.update(&id, |n| n.outputs.retain(|t| *t != target)))
                            }
                        },
                        "Remove broken link · {missing}"
                    }
                }
                label { "Title" }
                input {
                    value: "{node.title}",
                    oninput: move |evt: FormEvent| {
                        let value = evt.value();
                        nodes.write().edit(|g| g.update(&title_node_id, |n| n.title = value));
                    },
                }
                label { "Speaker" }
                input {
                    value: "{node.speaker.clone().unwrap_or_default()}",
                    placeholder: "Optional speaker",
                    oninput: move |evt: FormEvent| {
                        let value = evt.value();
                        nodes
                            .write()
                            .edit(|g| {
                                g.update(
                                    &speaker_node_id,
                                    |n| n.speaker = (!value.is_empty()).then_some(value),
                                )
                            });
                    },
                }
                if let Some(speaker) = &node.speaker {
                    panels::SpeakerEditor { nodes, name: speaker.clone() }
                }
                label { "Dialog Text" }
                textarea {
                    value: "{node.text}",
                    rows: 6,
                    oninput: move |evt: FormEvent| {
                        let value = evt.value();
                        nodes.write().edit(|g| g.update(&text_node_id, |n| n.text = value));
                    },
                }
                if node.kind == NodeKind::Choice {
                    div { class: "inspector-choice-editor",
                        h4 { "Choice Options" }
                        details { class: "rule-help",
                            summary { "How rules work" }
                            p {
                                "Define variables first. Show if checks every comma-separated comparison. On choice applies changes in order."
                            }
                            code { "coins >= 2, key == false" }
                            p {
                                "Use = to set, += to add, or -= to spend. Leave both fields blank for an ordinary choice."
                            }
                        }
                        {
                            node.choices
                                .iter()
                                .enumerate()
                                .map(|(idx, choice)| {
                                    let choice = choice.clone();
                                    let input_node_id = node_id.clone();
                                    let input_choice_id = choice.id.clone();
                                    let remove_node_id = node_id.clone();
                                    let remove_choice_id = choice.id.clone();
                                    rsx! {
                                        div { class: "inspector-choice-row",
                                            label { "Option {idx + 1}" }
                                            input {
                                                value: "{choice.label}",
                                                oninput: move |evt: FormEvent| {
                                                    let value = evt.value();
                                                    nodes.write().edit(|g| g.label(&input_node_id, &input_choice_id, value));
                                                },
                                            }
                                            RuleFields { nodes, node_id: node_id.clone(), choice: choice.clone() }
                                            label { "Destination" }
                                            select {
                                                aria_label: "Destination",
                                                value: choice.target.clone().unwrap_or_default(),
                                                onchange: {
                                                    let id = node_id.clone();
                                                    let option = choice.id.clone();
                                                    move |e| nodes.write().edit(|g| g.target(&id, &option, e.value()))
                                                },
                                                option { value: "", "No target" }
                                                for dest in &snapshot_nodes {
                                                    option { value: dest.id.clone(), "{dest.title}" }
                                                }
                                            }
                                            button {
                                                class: "danger",
                                                onclick: move |evt| {
                                                    evt.stop_propagation();
                                                    nodes.write().edit(|g| g.remove_choice(&remove_node_id, &remove_choice_id));
                                                },
                                                "Remove"
                                            }
                                        }
                                    }
                                })
                        }
                        button {
                            class: "ghost",
                            onclick: {
                                let add_node_id = node_id.clone();
                                move |_| nodes.write().edit(|g| g.add_choice(&add_node_id))
                            },
                            "Add Choice"
                        }
                    }
                }
                div { class: "inspector-actions",
                    button {
                        onclick: {
                            let focus_data = node.clone();
                            move |_| focus_on_node(&focus_data, ui)
                        },
                        "Focus Node"
                    }
                    button { onclick: move |_| duplicate_selection(nodes, ui), "Duplicate" }
                    button {
                        class: "danger",
                        onclick: move |_| delete_selection(nodes, ui),
                        "Delete"
                    }
                }
            }
        }
    } else {
        rsx! {
            p { class: "placeholder", "Select a node to edit its properties." }
        }
    };
    let export_json = if snapshot_nodes.len() <= 100 || *show_json.read() {
        serde_json::to_string_pretty(&snapshot_nodes).ok()
    } else {
        None
    };
    let size = viewport();
    let large = snapshot_nodes.len() > 100;
    let visible = |node: &DialogNode| {
        let Point { x, y } = node.position;
        let z = snapshot_ui.zoom;
        let p = snapshot_ui.pan;
        let height = 260. + node.choices.len() as f32 * 86.;
        !large
            || (x * z + p.x < size.x + 80.
                && (x + NODE_WIDTH) * z + p.x > -80.
                && y * z + p.y < size.y + 80.
                && (y + height) * z + p.y > -80.)
    };
    let connection_paths = compute_connection_paths(&snapshot_nodes, visible);
    let zoom_display = format!("{:.0}%", snapshot_ui.zoom * 100.0);

    let canvas_grid_offset = format!(
        "{}px {}px",
        snapshot_ui.pan.x % GRID_SIZE,
        snapshot_ui.pan.y % GRID_SIZE
    );

    let handle_pointer_move = {
        move |evt: PointerEvent| {
            let cursor = pointer_position(&evt);
            let (drag_state, pan_state, zoom, snap_to_grid) = {
                let state = ui.read();
                (
                    state.dragging.clone(),
                    state.panning.clone(),
                    state.zoom,
                    state.snap_to_grid,
                )
            };
            // Cursor motion alone should not rerender and serialize the graph.
            last_cursor.set(cursor);

            if let Some(drag) = drag_state {
                if (cursor.x - drag.pointer_start.x).hypot(cursor.y - drag.pointer_start.y) < 4.
                    && drag.preview == drag.node_start
                {
                    return;
                }
                if let Some(active) = &mut ui.write().dragging {
                    active.preview = drag.position(cursor, zoom, snap_to_grid);
                }
            } else if let Some(panning) = pan_state {
                let mut state = ui.write();
                state.moved = true;
                state.pan = Point {
                    x: panning.pan_start.x + (cursor.x - panning.pointer_start.x),
                    y: panning.pan_start.y + (cursor.y - panning.pointer_start.y),
                };
            }
        }
    };

    let stop_dragging = {
        move |_evt: PointerEvent| {
            let mut state = ui.write();
            if let Some(drag) = state.dragging.take()
                && drag.preview != drag.node_start
            {
                state.moved = true;
                if !state.selection.contains(&drag.node_id) {
                    state.selection = vec![drag.node_id.clone()];
                }
                nodes
                    .write()
                    .edit(|g| drag.translate(&mut g.0, &state.selection));
            }
            state.panning = None;
        }
    };

    let handle_wheel = {
        move |evt: WheelEvent| {
            let delta_vector = evt.data().delta().strip_units();
            if delta_vector.y.abs() < f64::EPSILON {
                return;
            }
            let zoom_factor = if delta_vector.y > 0.0 { 0.9 } else { 1.1 };
            let mut state = ui.write();
            let cursor = *last_cursor.peek();
            let new_zoom = (state.zoom * zoom_factor).clamp(0.3, 2.5);
            if (new_zoom - state.zoom).abs() < f32::EPSILON {
                return;
            }

            let world_before = screen_to_world(cursor, state.pan, state.zoom);
            state.zoom = new_zoom;
            state.pan = Point {
                x: cursor.x - world_before.x * state.zoom,
                y: cursor.y - world_before.y * state.zoom,
            };
        }
    };

    let deselect_canvas = {
        move |_| {
            let mut state = ui.write();
            if state.moved {
                state.moved = false;
                return;
            }
            if state.connecting.is_some() {
                state.connecting = None;
            } else {
                state.selection.clear();
            }
        }
    };

    let handle_key = {
        let nodes_signal = nodes;
        let mut ui_signal = ui;
        move |evt: KeyboardEvent| {
            let mut handled = false;
            match evt.key() {
                Key::Delete | Key::Backspace => {
                    if !ui_signal.read().selection.is_empty() {
                        delete_selection(nodes_signal, ui_signal);
                        handled = true;
                    }
                }
                Key::Character(character) => {
                    let normalized = character.to_lowercase();
                    let modifiers = evt.modifiers();
                    let shift = modifiers.contains(Modifiers::SHIFT);
                    match normalized.as_str() {
                        "f" => {
                            if shift {
                                frame_all_nodes(nodes_signal, ui_signal);
                            } else if let Some(selected) = {
                                let state = ui_signal.read();
                                state.selection.last().cloned()
                            } {
                                focus_on_node_by_id(&selected, nodes_signal, ui_signal);
                            }
                            handled = true;
                        }
                        "d" if shift => {
                            if !ui_signal.read().selection.is_empty() {
                                duplicate_selection(nodes_signal, ui_signal);
                                handled = true;
                            }
                        }
                        "g" if shift => {
                            {
                                let mut state = ui_signal.write();
                                state.snap_to_grid = !state.snap_to_grid;
                            }
                            handled = true;
                        }
                        _ => {}
                    }
                }
                _ => {}
            }

            if handled {
                evt.prevent_default();
            }
        }
    };

    rsx! {
        style { "{STYLE}" }
        div { class: "app-shell", tabindex: "0", onkeydown: handle_key,
            div { class: "app-header",
                h1 { "Dialog Editor" }
                div { class: "header-actions",
                    span { class: "save-status", role: "status", "{status}" }
                    button {
                        class: "secondary",
                        disabled: !can_undo,
                        title: "Ctrl+Z",
                        onclick: move |_| step(nodes, ui, false),
                        "Undo"
                    }
                    button {
                        class: "secondary",
                        disabled: !can_redo,
                        title: "Ctrl+Shift+Z",
                        onclick: move |_| step(nodes, ui, true),
                        "Redo"
                    }
                    button {
                        class: "ghost",
                        onclick: move |_| {
                            if web_sys::window()
                                .is_some_and(|w| {
                                    w.confirm_with_message(
                                            "Replace the browser draft with a blank canvas? You can undo until you reload.",
                                        )
                                        .unwrap_or(false)
                                })
                            {
                                if !nodes.read().confirm_replacement() {
                                    return;
                                }
                                nodes.write().fresh();
                                ui.set(EditorUiState::default());
                                import_buffer.set(String::new());
                                import_error.set(String::new());
                            }
                        },
                        "Start fresh"
                    }
                    button { onclick: move |_| playing.set(true), "Play" }
                    button {
                        class: "share",
                        onclick: move |_| {
                            if let Err(message) = export::download(nodes.read().nodes())
                                && let Some(window) = web_sys::window()
                            {
                                let _ = window.alert_with_message(message);
                            }
                        },
                        "Export playable story"
                    }
                    span { "Nodes: {snapshot_nodes.len()}" }
                    span { "Zoom: {zoom_display}" }
                }
            }
            if nodes.read().conflict {
                div { class: "conflict",
                    span { "Keep this tab open until you choose a draft." }
                    button {
                        onclick: move |_| {
                            if web_sys::window()
                                .is_some_and(|w| {
                                    w.confirm_with_message(
                                            "Replace the shared browser draft with this tab’s version?",
                                        )
                                        .unwrap_or(false)
                                })
                            {
                                if !nodes.read().confirm_shared_replacement() {
                                    return;
                                }
                                nodes.write().keep_tab_copy();
                            }
                        },
                        "Keep this tab"
                    }
                    if !nodes.read().corrupt {
                        button {
                            class: "secondary",
                            onclick: move |_| {
                                if web_sys::window()
                                    .is_some_and(|w| {
                                        w.confirm_with_message(
                                                "Replace this tab’s edits with the browser draft?",
                                            )
                                            .unwrap_or(false)
                                    })
                                {
                                    if !nodes.read().confirm_replacement() {
                                        return;
                                    }
                                    nodes.write().use_browser_copy();
                                    ui.set(EditorUiState::default());
                                }
                            },
                            "Load browser draft"
                        }
                    }
                }
            }
            div { class: "content",
                div {
                    class: "canvas",
                    onpointermove: handle_pointer_move,
                    onpointerup: stop_dragging,
                    onpointercancel: stop_dragging,
                    onpointerleave: stop_dragging,
                    onclick: deselect_canvas,
                    onwheel: handle_wheel,
                    onpointerdown: {
                        move |evt: PointerEvent| {
                            let button = pointer_button(&evt);
                            if matches!(button, Some(MouseButton::Auxiliary | MouseButton::Primary)) {
                                ui.write().moved = false;
                                let cursor = pointer_position(&evt);
                                let mut state = ui.write();
                                last_cursor.set(cursor);
                                state.panning = Some(PanState {
                                    pointer_start: cursor,
                                    pan_start: state.pan,
                                });
                            }
                        }
                    },
                    oncontextmenu: move |evt| evt.stop_propagation(),
                    style: format!("background-position: {grid_offset};", grid_offset = canvas_grid_offset),
                    div {
                        class: "zoom-controls",
                        onpointerdown: move |e| e.stop_propagation(),
                        onclick: move |e| e.stop_propagation(),
                        button {
                            aria_label: "Zoom out",
                            onclick: move |_| zoom_by(ui, 0.8),
                            "−"
                        }
                        button {
                            aria_label: "Fit story",
                            onclick: move |_| frame_all_nodes(nodes, ui),
                            "{zoom_display}"
                        }
                        button {
                            aria_label: "Zoom in",
                            onclick: move |_| zoom_by(ui, 1.25),
                            "+"
                        }
                    }
                    div {
                        class: "canvas-inner",
                        style: format!(
                            "width: {0}px; height: {0}px; transform: translate({2}px, {3}px) scale({1});",
                            CANVAS_EXTENT,
                            snapshot_ui.zoom,
                            snapshot_ui.pan.x,
                            snapshot_ui.pan.y,
                        ),
                        svg {
                            class: "connection-layer",
                            view_box: "0 0 {CANVAS_EXTENT} {CANVAS_EXTENT}",
                            width: CANVAS_EXTENT as f64,
                            height: CANVAS_EXTENT as f64,
                            {
                                connection_paths
                                    .iter()
                                    .enumerate()
                                    .map(|(idx, path)| {
                                        rsx! {
                                            path {
                                                key: "conn-{idx}",
                                                d: "{bezier_path(path.start, path.end)}",
                                                stroke: "{path.color}",
                                                fill: "transparent",
                                                stroke_width: "2",
                                            }
                                        }
                                    })
                            }
                        }
                        {
                            snapshot_nodes
                                .iter()
                                .filter(|n| visible(n))
                                .map(|node_ref| {
                                    let node = node_ref.clone();
                                    let connecting_state = connecting_snapshot.clone();
                                    let is_selected = snapshot_ui.selection.contains(&node.id);
                                    let is_connecting_source = match &connecting_state {
                                        Some(ConnectionSource::Output { node_id }) => node_id == &node.id,
                                        Some(ConnectionSource::Choice { node_id, .. }) => node_id == &node.id,
                                        None => false,
                                    };
                                    let disable_output_connect = matches!(
                                        &connecting_state,
                                        Some(ConnectionSource::Output { node_id })
                                        if node_id == &node.id
                                    );
                                    let mut class_tokens = vec!["node-card".to_string()];
                                    if is_selected {
                                        class_tokens.push("selected".into());
                                    }
                                    if is_connecting_source {
                                        class_tokens.push("connecting".into());
                                    }
                                    let class_attr = class_tokens.join(" ");
                                    let node_style = format!(
                                        "left: {}px; top: {}px;",
                                        node.position.x,
                                        node.position.y,
                                    );
                                    rsx! {
                                        div {
                                            key: "{node.id}",
                                            class: "{class_attr}",
                                            style: "{node_style}",
                                            onclick: {
                                                let mut ui_signal = ui;
                                                let mut nodes_signal = nodes;
                                                let node_id = node.id.clone();
                                                move |evt| {
                                                    evt.stop_propagation();
                                                    show_inspector();
                                                    let mut state = ui_signal.write();
                                                    if let Some(source) = state.connecting.clone() {
                                                        state.connecting = None;
                                                        state.selection = vec![node_id.clone()];
                                                        drop(state);
                                                        nodes_signal.write().edit(|g| g.connect(&source, &node_id));
                                                    } else if state.moved {
                                                        state.moved = false;
                                                    } else if state.multi
                                                        || evt
                                                            .modifiers()
                                                            .intersects(Modifiers::SHIFT | Modifiers::CONTROL | Modifiers::META)
                                                    {
                                                        if let Some(i) = state.selection.iter().position(|id| id == &node_id) {
                                                            state.selection.remove(i);
                                                        } else {
                                                            state.selection.push(node_id.clone());
                                                        }
                                                    } else {
                                                        state.selection = vec![node_id.clone()];
                                                    }
                                                }
                                            },
                                            onpointerdown: {
                                                let mut ui_signal = ui;
                                                let node_id = node.id.clone();
                                                move |evt: PointerEvent| {
                                                    evt.stop_propagation();
                                                    let cursor = pointer_position(&evt);
                                                    let button = pointer_button(&evt);
                                                    if button == Some(MouseButton::Primary) {
                                                        let mut state = ui_signal.write();
                                                        last_cursor.set(cursor);
                                                        state.moved = false;
                                                        state.dragging = Some(DragState {
                                                            node_id: node_id.clone(),
                                                            pointer_start: cursor,
                                                            node_start: node.position,
                                                            preview: node.position,
                                                        });
                                                    } else if button == Some(MouseButton::Auxiliary) {
                                                        let mut state = ui_signal.write();
                                                        last_cursor.set(cursor);
                                                        state.panning = Some(PanState {
                                                            pointer_start: cursor,
                                                            pan_start: state.pan,
                                                        });
                                                    }
                                                }
                                            },
                                            div { class: "node-header",
                                                span { class: "node-kind {node.kind.class_name()}", "{node.kind.label()}" }
                                                strong { "{node.title}" }
                                            }
                                            if let Some(speaker) = &node.speaker {
                                                p { class: "node-speaker",
                                                    if let Some(profile) = snapshot_nodes[0].cast.get(speaker) {
                                                        if let Some(pic) = &profile.portrait {
                                                            img { src: pic.clone(), alt: "" }
                                                        }
                                                        span { color: profile.color.clone(), "{speaker}" }
                                                    } else {
                                                        "{speaker}"
                                                    }
                                                }
                                            }
                                            p { class: "node-preview", "{truncate_text(&node.text, 120)}" }
                                            div { class: "node-actions",
                                                if matches!(node.kind, NodeKind::Start | NodeKind::Dialog) {
                                                    button {
                                                        onclick: {
                                                            let mut ui_signal = ui;
                                                            let node_id = node.id.clone();
                                                            move |evt| {
                                                                evt.stop_propagation();
                                                                let mut state = ui_signal.write();
                                                                state.connecting = Some(ConnectionSource::Output {
                                                                    node_id: node_id.clone(),
                                                                });
                                                            }
                                                        },
                                                        disabled: disable_output_connect,
                                                        "Connect"
                                                    }
                                                }
                                                if node.kind == NodeKind::Choice {
                                                    button {
                                                        onclick: {
                                                            let node_id = node.id.clone();
                                                            move |evt| {
                                                                evt.stop_propagation();
                                                                nodes.write().edit(|g| g.add_choice(&node_id));
                                                            }
                                                        },
                                                        "Add Choice"
                                                    }
                                                }
                                            }
                                            if node.kind == NodeKind::Choice {
                                                div { class: "choice-list",
                                                    {
                                                        node.choices
                                                            .iter()
                                                            .enumerate()
                                                            .map(|(idx, choice)| {
                                                                let choice = choice.clone();
                                                                let node_id = node.id.clone();
                                                                let mut ui_signal = ui;
                                                                rsx! {
                                                                    div { class: "choice-row",
                                                                        span { "{idx + 1}. {choice.label}" }
                                                                        if let Some(target) = &choice.target {
                                                                            span { class: "choice-target", "→ {resolve_title(&title_lookup, target)}" }
                                                                        } else {
                                                                            span { class: "choice-target none", "No target" }
                                                                        }
                                                                        button {
                                                                            onclick: move |evt| {
                                                                                evt.stop_propagation();
                                                                                let mut state = ui_signal.write();
                                                                                state.connecting = Some(ConnectionSource::Choice {
                                                                                    node_id: node_id.clone(),
                                                                                    choice_id: choice.id.clone(),
                                                                                });
                                                                            },
                                                                            "Connect"
                                                                        }
                                                                    }
                                                                }
                                                            })
                                                    }
                                                }
                                            }
                                        }
                                    }
                                })
                        }
                    }
                }
                div {
                    class: "sidebar",
                    // Keep canvas shortcuts from handling text edits in the inspector.
                    onkeydown: move |evt: KeyboardEvent| evt.stop_propagation(),
                    div { class: "selection-tools",
                        button {
                            class: "toggle",
                            aria_pressed: multi,
                            onclick: move |_| ui.write().multi = !multi,
                            if multi {
                                "Selecting · {count}"
                            } else {
                                "Multi-select"
                            }
                        }
                        if count > 1 {
                            button { onclick: move |_| duplicate_selection(nodes, ui),
                                "Copy {count}"
                            }
                            button {
                                class: "danger",
                                onclick: move |_| delete_selection(nodes, ui),
                                "Delete {count}"
                            }
                        }
                    }
                    panels::LiveCheck {
                        nodes,
                        on_play: move |_| checking.set(true),
                        on_jump: move |index| jump_to_finding(index, nodes, ui),
                    }
                    if !large {
                        select {
                            class: "jump",
                            aria_label: "Jump to node",
                            value: selected_id.clone().unwrap_or_default(),
                            onchange: move |event| {
                                let id = event.value();
                                if id.is_empty() {
                                    ui.write().selection.clear();
                                } else {
                                    if multi {
                                        let mut state = ui.write();
                                        if !state.selection.contains(&id) {
                                            state.selection.push(id.clone());
                                        }
                                    } else {
                                        ui.write().selection = vec![id.clone()];
                                    }
                                    focus_on_node_by_id(&id, nodes, ui);
                                }
                                show_inspector();
                            },
                            option { value: "", "Jump to a node…" }
                            for n in &snapshot_nodes {
                                option { value: n.id.clone(), "{n.title}" }
                            }
                        }
                    }
                    div { class: "studio-tools",
                        button {
                            class: "secondary",
                            onclick: move |_| welcome.set(true),
                            "Stories"
                        }
                        button {
                            class: "secondary",
                            onclick: move |_| {
                                nodes.write().edit(|g| analysis::arrange(&mut g.0));
                                frame_all_nodes(nodes, ui);
                            },
                            "Arrange"
                        }
                        button { onclick: move |_| checking.set(true), "Check paths" }
                    }
                    small { class: "word-count", "{word_count} words" }
                    h2 { "Add a node" }
                    div { class: "toolbar",
                        button { onclick: move |_| add_node(NodeKind::Start, nodes, ui),
                            "Start"
                        }
                        button { onclick: move |_| add_node(NodeKind::Dialog, nodes, ui),
                            "Dialog"
                        }
                        button { onclick: move |_| add_node(NodeKind::Choice, nodes, ui),
                            "Choice"
                        }
                        button { onclick: move |_| add_node(NodeKind::End, nodes, ui),
                            "End"
                        }
                    }
                    div { class: "canvas-controls",
                        button {
                            class: format!("toggle {}", if snapshot_ui.snap_to_grid { "active" } else { "" }),
                            onclick: {
                                move |_| {
                                    let mut state = ui.write();
                                    state.snap_to_grid = !state.snap_to_grid;
                                }
                            },
                            if snapshot_ui.snap_to_grid {
                                "Snap: On"
                            } else {
                                "Snap: Off"
                            }
                        }
                        button {
                            class: "secondary",
                            onclick: move |_| frame_all_nodes(nodes, ui),
                            "Frame All"
                        }
                    }
                    div { class: "search-panel",
                        label { "Search all lines" }
                        input {
                            r#type: "search",
                            placeholder: "Find a line, choice or speaker…",
                            value: "{search_query}",
                            oninput: move |evt: FormEvent| {
                                let mut state = ui.write();
                                state.search_query = evt.value();
                            },
                        }
                        if !search_results.is_empty() {
                            ul { class: "search-results",
                                {
                                    search_results

                                        .iter()
                                        .map(|(id, title)| {
                                            let node_id = id.clone();
                                            let title_text = title.clone();
                                            rsx! {
                                                li {
                                                    onclick: move |_| {
                                                        {
                                                            let mut state = ui.write();
                                                            state.selection = vec![node_id.clone()];
                                                        }
                                                        show_inspector();
                                                        focus_on_node_by_id(&node_id, nodes, ui);
                                                    },
                                                    "{title_text}"
                                                }
                                            }
                                        })
                                }
                            }
                        } else if !search_query.trim().is_empty() {
                            p { class: "search-empty", "No matches." }
                        }
                    }
                    VariablesPanel { nodes }
                    TweeImport { nodes, ui }
                    panels::SourceExport { nodes }
                    {inspector_panel}
                    div { class: "export-section",
                        h3 { "Export JSON" }
                        if large {
                            button { onclick: move |_| show_json.toggle(),
                                if *show_json.read() {
                                    "Hide JSON"
                                } else {
                                    "Show JSON"
                                }
                            }
                        }
                        if let Some(export_json) = export_json {
                            textarea {
                                readonly: true,
                                rows: 10,
                                value: "{export_json}",
                            }
                        }
                        h4 { "Load JSON" }
                        textarea {
                            rows: 6,
                            placeholder: "Paste dialog JSON here",
                            value: "{import_value}",
                            oninput: move |evt: FormEvent| import_buffer.set(evt.value()),
                        }
                        button {
                            onclick: {
                                move |_| {
                                    let data = import_buffer.read().clone();
                                    match Graph::parse(&data) {
                                        Err(message) => {
                                            import_error.set(format!("Could not load JSON · {message}"))
                                        }
                                        Ok(parsed) => {
                                            show_json.set(false);
                                            nodes.write().edit(|g| *g = parsed);
                                            import_error.set(String::new());
                                            let mut state = ui.write();
                                            state.selection.clear();
                                            state.connecting = None;
                                            import_buffer.set(String::new());
                                        }
                                    }
                                }
                            },
                            "Load"
                        }
                        if !import_error.read().is_empty() {
                            p { role: "alert", "{import_error}" }
                        }
                    }
                }
            }
        }
    }
}

fn delete_selection(mut nodes: Signal<Draft>, mut ui: Signal<EditorUiState>) {
    let mut state = ui.write();
    nodes.write().edit(|g| g.delete(&state.selection));
    state.selection.clear();
    state.connecting = None;
}

fn duplicate_selection(mut nodes: Signal<Draft>, mut ui: Signal<EditorUiState>) {
    let ids = ui.read().selection.clone();
    let copies = nodes.write().edit(|g| g.duplicate(&ids));
    if copies.len() == 1 {
        focus_on_node_by_id(&copies[0], nodes, ui);
    }
    ui.write().selection = copies;
}

fn narrow() -> bool {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|w| w.as_f64())
        .is_some_and(|w| w <= 740.)
}

fn jump_to_finding(index: usize, nodes: Signal<Draft>, mut ui: Signal<EditorUiState>) {
    let draft = nodes.read();
    let Some(node) = draft.nodes().get(index) else {
        return;
    };
    {
        let mut state = ui.write();
        state.selection = vec![node.id.clone()];
        state.multi = false;
        state.connecting = None;
        state.search_query.clear();
        state.zoom = 1.;
        // When coming from the full report the canvas hasn't mounted yet.
        state.pan = Point {
            x: 40. - node.position.x,
            y: 32. - node.position.y,
        };
    }
    if let Some(panel) = element(".sidebar") {
        focus_on_node(node, ui);
        panel.set_scroll_top(0);
    }
}

fn show_inspector() {
    if narrow()
        && let Some(panel) = element(".sidebar")
    {
        panel.set_scroll_top(0);
    }
}

fn add_node(kind: NodeKind, mut nodes: Signal<Draft>, mut ui: Signal<EditorUiState>) {
    nodes.write().edit(|g| g.add(kind));
    if let Some(node) = nodes.read().nodes().last() {
        ui.write().selection = vec![node.id.clone()];
        focus_on_node(node, ui);
        show_inspector();
    }
}

fn element(selector: &str) -> Option<web_sys::Element> {
    web_sys::window()?
        .document()?
        .query_selector(selector)
        .ok()
        .flatten()
}

fn viewport() -> Point {
    element(".canvas")
        .map(|e| Point {
            x: e.client_width() as f32,
            y: e.client_height() as f32,
        })
        .unwrap_or(Point {
            x: VIEWPORT_WIDTH,
            y: VIEWPORT_HEIGHT,
        })
}

fn zoom_by(mut ui: Signal<EditorUiState>, scale: f32) {
    let size = viewport();
    let center = Point {
        x: size.x / 2.,
        y: size.y / 2.,
    };
    let mut state = ui.write();
    let point = screen_to_world(center, state.pan, state.zoom);
    state.zoom = (state.zoom * scale).clamp(0.1, 2.5);
    state.pan = Point {
        x: center.x - point.x * state.zoom,
        y: center.y - point.y * state.zoom,
    };
}

fn frame_all_nodes(nodes: Signal<Draft>, mut ui: Signal<EditorUiState>) {
    let draft = nodes.read();
    let list = draft.nodes();
    if list.is_empty() {
        return;
    }
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for node in list.iter() {
        min_x = min_x.min(node.position.x);
        min_y = min_y.min(node.position.y);
        max_x = max_x.max(node.position.x + NODE_WIDTH);
        max_y = max_y.max(node.position.y + NODE_HEIGHT);
    }
    drop(draft);
    let width = (max_x - min_x).max(1.0);
    let height = (max_y - min_y).max(1.0);
    let size = viewport();
    let avail_w = (size.x - 56.).max(100.);
    let avail_h = (size.y - 92.).max(100.);
    let zoom_x = (avail_w / width).min(2.5);
    let zoom_y = (avail_h / height).min(2.5);
    let new_zoom = zoom_x.min(zoom_y).clamp(0.05, 1.25);
    let center_x = min_x + width / 2.0;
    let center_y = min_y + height / 2.0;
    let mut state = ui.write();
    state.zoom = new_zoom;
    state.pan = Point {
        x: size.x * 0.5 - center_x * new_zoom,
        y: (size.y - 44.) * 0.5 - center_y * new_zoom,
    };
}

fn focus_on_node(node: &DialogNode, mut ui: Signal<EditorUiState>) {
    let mut state = ui.write();
    let size = viewport();
    if narrow() || state.zoom < 0.5 {
        state.zoom = 1.;
    }
    let zoom = state.zoom;
    let target = Point {
        x: (size.x - NODE_WIDTH * zoom) * 0.5,
        y: ((size.y - NODE_HEIGHT * zoom) * 0.3).max(15.),
    };
    state.pan = Point {
        x: target.x - node.position.x * zoom,
        y: target.y - node.position.y * zoom,
    };
}

fn focus_on_node_by_id(node_id: &str, nodes: Signal<Draft>, ui: Signal<EditorUiState>) {
    if let Some(node) = nodes
        .read()
        .nodes()
        .iter()
        .find(|n| n.id == node_id)
        .cloned()
    {
        focus_on_node(&node, ui);
    }
}

fn compute_connection_paths(
    nodes: &[DialogNode],
    visible: impl Fn(&DialogNode) -> bool,
) -> Vec<ConnectionPath> {
    let by_id: HashMap<_, _> = nodes.iter().map(|n| (&n.id, n)).collect();
    let mut paths = Vec::new();
    for node in nodes {
        for target in &node.outputs {
            if let Some(target_node) = by_id.get(target)
                && (visible(node) || visible(target_node))
            {
                paths.push(ConnectionPath {
                    start: Point {
                        x: node.position.x + NODE_WIDTH,
                        y: node.position.y + NODE_HEIGHT * 0.5,
                    },
                    end: Point {
                        x: target_node.position.x,
                        y: target_node.position.y + NODE_HEIGHT * 0.5,
                    },
                    color: node.kind.color().to_string(),
                });
            }
        }

        if node.kind == NodeKind::Choice {
            for (index, choice) in node.choices.iter().enumerate() {
                if let Some(target_id) = &choice.target
                    && let Some(target_node) = by_id.get(target_id)
                    && (visible(node) || visible(target_node))
                {
                    paths.push(ConnectionPath {
                        start: Point {
                            x: node.position.x + NODE_WIDTH,
                            y: node.position.y + 50.0 + 24.0 * index as f32,
                        },
                        end: Point {
                            x: target_node.position.x,
                            y: target_node.position.y + NODE_HEIGHT * 0.5,
                        },
                        color: "#facc15".to_string(),
                    });
                }
            }
        }
    }
    paths
}

fn pointer_position(evt: &PointerEvent) -> Point {
    let coords = evt.data().client_coordinates();
    Point {
        x: coords.x as f32,
        y: coords.y as f32,
    }
}

fn pointer_button(evt: &PointerEvent) -> Option<MouseButton> {
    evt.data().trigger_button()
}

fn screen_to_world(point: Point, pan: Point, zoom: f32) -> Point {
    Point {
        x: (point.x - pan.x) / zoom,
        y: (point.y - pan.y) / zoom,
    }
}

fn truncate_text(text: &str, max: usize) -> String {
    let single_line = text.replace('\n', " ");
    let char_count = single_line.chars().count();
    if char_count <= max {
        single_line
    } else {
        let truncated: String = single_line.chars().take(max).collect();
        format!("{truncated}…")
    }
}

fn resolve_title(map: &HashMap<String, String>, id: &str) -> String {
    map.get(id)
        .cloned()
        .unwrap_or_else(|| "Unknown".to_string())
}

fn bezier_path(start: Point, end: Point) -> String {
    let mid_x = (start.x + end.x) / 2.0;
    format!(
        "M {sx} {sy} C {mx} {sy}, {mx} {ey}, {ex} {ey}",
        sx = start.x,
        sy = start.y,
        mx = mid_x,
        ey = end.y,
        ex = end.x
    )
}

#[derive(Clone, Debug)]
struct EditorUiState {
    selection: Vec<String>,
    multi: bool,
    moved: bool,
    dragging: Option<DragState>,
    panning: Option<PanState>,
    connecting: Option<ConnectionSource>,
    pan: Point,
    zoom: f32,
    search_query: String,
    snap_to_grid: bool,
}

impl Default for EditorUiState {
    fn default() -> Self {
        Self {
            selection: vec![],
            multi: false,
            moved: false,
            dragging: None,
            panning: None,
            connecting: None,
            pan: Point { x: 80.0, y: 80.0 },
            zoom: 1.0,
            search_query: String::new(),
            snap_to_grid: false,
        }
    }
}

#[derive(Clone, Debug)]
struct PanState {
    pointer_start: Point,
    pan_start: Point,
}

#[derive(Clone, Debug)]
struct ConnectionPath {
    start: Point,
    end: Point,
    color: String,
}

const STYLE: &str = include_str!("style.css");

fn step(mut nodes: Signal<Draft>, mut ui: Signal<EditorUiState>, redo: bool) {
    nodes.write().step(redo);
    let mut state = ui.write();
    state.dragging = None;
    state.panning = None;
    state.connecting = None;
    state
        .selection
        .retain(|id| nodes.read().nodes().iter().any(|n| &n.id == id));
}

// Capture before the sidebar stops propagation, including when focus is on the page body.
fn use_history_keys(
    nodes: Signal<Draft>,
    ui: Signal<EditorUiState>,
    playing: Signal<bool>,
    welcome: Signal<bool>,
    checking: Signal<bool>,
) {
    use wasm_bindgen::{JsCast, closure::Closure};
    let listener = use_hook(move || {
        let window = web_sys::window()?;
        let handler = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
            move |key: web_sys::KeyboardEvent| {
                if !*playing.peek()
                    && !*welcome.peek()
                    && !*checking.peek()
                    && (key.ctrl_key() || key.meta_key())
                    && !key.alt_key()
                    && key.key().eq_ignore_ascii_case("z")
                {
                    // Search and unsubmitted JSON have their own native text history.
                    if key
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        .is_some_and(|e| {
                            e.matches(
                                "input[type=search], .variables input, .twee textarea, .export-section textarea:not([readonly])",
                            )
                            .unwrap_or(false)
                        })
                    {
                        return;
                    }
                    key.prevent_default();
                    step(nodes, ui, key.shift_key());
                }
            },
        );
        window
            .add_event_listener_with_callback_and_bool(
                "keydown",
                handler.as_ref().unchecked_ref(),
                true,
            )
            .ok()?;
        Some(std::rc::Rc::new(handler))
    });
    dioxus::dioxus_core::use_drop(move || {
        if let (Some(window), Some(handler)) = (web_sys::window(), listener) {
            let _ = window.remove_event_listener_with_callback_and_bool(
                "keydown",
                handler.as_ref().as_ref().unchecked_ref(),
                true,
            );
        }
    });
}
