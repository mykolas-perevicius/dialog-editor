#![allow(non_snake_case)]

use dioxus::events::{FormEvent, KeyboardEvent, PointerEvent, WheelEvent};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use keyboard_types::{Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

const CANVAS_EXTENT: f32 = 3600.0;
const NODE_WIDTH: f32 = 240.0;
const NODE_HEIGHT: f32 = 150.0;
const GRID_SIZE: f32 = 50.0;
const VIEWPORT_WIDTH: f32 = 1280.0;
const VIEWPORT_HEIGHT: f32 = 720.0;
const FRAME_MARGIN: f32 = 200.0;

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut nodes = use_signal(sample_dialog);
    let mut ui = use_signal(EditorUiState::default);
    let mut import_buffer = use_signal(String::new);

    let snapshot_nodes = nodes.read().clone();
    let snapshot_ui = ui.read().clone();
    let selected_id = snapshot_ui.selected_node.clone();
    let connecting_snapshot = snapshot_ui.connecting.clone();
    let import_value = import_buffer.read().clone();
    let title_lookup: HashMap<String, String> = snapshot_nodes
        .iter()
        .map(|node| (node.id.clone(), node.title.clone()))
        .collect();
    let search_query = snapshot_ui.search_query.clone();
    let search_results: Vec<(String, String)> = if search_query.trim().is_empty() {
        Vec::new()
    } else {
        let query = search_query.to_lowercase();
        snapshot_nodes
            .iter()
            .filter(|node| {
                node.title.to_lowercase().contains(&query)
                    || node
                        .speaker
                        .as_ref()
                        .is_some_and(|s| s.to_lowercase().contains(&query))
                    || node.text.to_lowercase().contains(&query)
            })
            .take(12)
            .map(|node| (node.id.clone(), node.title.clone()))
            .collect()
    };
    let inspector_node = selected_id
        .as_ref()
        .and_then(|selected| snapshot_nodes.iter().find(|n| &n.id == selected))
        .cloned();
    let inspector_panel = if let Some(node) = inspector_node.clone() {
        let node_id = node.id.clone();
        let title_node_id = node_id.clone();
        let speaker_node_id = node_id.clone();
        let text_node_id = node_id.clone();
        let delete_node_id = node_id.clone();
        rsx! {
            div { class: "inspector",
                h3 { "Node Properties" }
                label { "Title" }
                input {
                    value: "{node.title}",
                    oninput: move |evt: FormEvent| {
                        let value = evt.value();
                        update_node_text(&title_node_id, nodes.clone(), move |n| n.title = value.clone());
                    },
                }
                label { "Speaker" }
                input {
                    value: "{node.speaker.clone().unwrap_or_default()}",
                    placeholder: "Optional speaker",
                    oninput: move |evt: FormEvent| {
                        let value = evt.value();
                        update_node_text(&speaker_node_id, nodes.clone(), move |n| {
                            let trimmed = value.trim().to_string();
                            n.speaker = if trimmed.is_empty() { None } else { Some(trimmed.clone()) };
                        });
                    },
                }
                label { "Dialog Text" }
                textarea {
                    value: "{node.text}",
                    rows: 6,
                    oninput: move |evt: FormEvent| {
                        let value = evt.value();
                        update_node_text(&text_node_id, nodes.clone(), move |n| n.text = value.clone());
                    },
                }
                if node.kind == NodeKind::Choice {
                    div { class: "inspector-choice-editor",
                        h4 { "Choice Options" }
                        {
                            node.choices.iter().enumerate().map(|(idx, choice)| {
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
                                                update_choice(&input_node_id, &input_choice_id, nodes.clone(), move |opt| opt.label = value.clone());
                                            },
                                        }
                                        if let Some(target) = &choice.target {
                                            small { "Target: {resolve_title(&title_lookup, target)}" }
                                        } else {
                                            small { class: "no-target", "Target: none" }
                                        }
                                        button {
                                            class: "danger",
                                            onclick: move |evt| {
                                                evt.stop_propagation();
                                                remove_choice(&remove_node_id, &remove_choice_id, nodes.clone());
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
                                move |_| add_choice_option(&add_node_id, nodes.clone())
                            },
                            "Add Choice"
                        }
                    }
                }
                div { class: "inspector-actions",
                    button {
                        onclick: {
                            let focus_data = node.clone();
                            move |_| focus_on_node(&focus_data, ui.clone())
                        },
                        "Focus Node"
                    }
                    button {
                        onclick: move |_| duplicate_node(&node_id, nodes.clone(), ui.clone()),
                        "Duplicate"
                    }
                    button {
                        class: "danger",
                        onclick: move |_| delete_node(&delete_node_id, nodes.clone(), ui.clone()),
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
    let export_json =
        serde_json::to_string_pretty(&snapshot_nodes).unwrap_or_else(|_| "[]".to_string());
    let connection_paths = compute_connection_paths(&snapshot_nodes);
    let zoom_display = format!("{:.0}%", snapshot_ui.zoom * 100.0);

    let canvas_grid_offset = format!(
        "{}px {}px",
        snapshot_ui.pan.x % GRID_SIZE,
        snapshot_ui.pan.y % GRID_SIZE
    );

    let handle_pointer_move = {
        let mut nodes = nodes.clone();
        let mut ui = ui.clone();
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
            {
                let mut state = ui.write();
                state.last_cursor = cursor;
            }

            if let Some(drag) = drag_state {
                let delta_screen = Point {
                    x: (cursor.x - drag.pointer_start.x) / zoom,
                    y: (cursor.y - drag.pointer_start.y) / zoom,
                };
                let mut new_position = Point {
                    x: drag.node_start.x + delta_screen.x,
                    y: drag.node_start.y + delta_screen.y,
                };
                if snap_to_grid {
                    new_position = snap_point(new_position);
                }
                let mut node_list = nodes.write();
                if let Some(node) = node_list.iter_mut().find(|n| n.id == drag.node_id) {
                    node.position = new_position;
                }
            } else if let Some(panning) = pan_state {
                let mut state = ui.write();
                state.pan = Point {
                    x: panning.pan_start.x + (cursor.x - panning.pointer_start.x),
                    y: panning.pan_start.y + (cursor.y - panning.pointer_start.y),
                };
            }
        }
    };

    let stop_dragging = {
        let mut ui = ui.clone();
        move |_evt: PointerEvent| {
            let mut state = ui.write();
            state.dragging = None;
            state.panning = None;
        }
    };

    let handle_wheel = {
        let mut ui = ui.clone();
        move |evt: WheelEvent| {
            let delta_vector = evt.data().delta().strip_units();
            if delta_vector.y.abs() < f64::EPSILON {
                return;
            }
            let zoom_factor = if delta_vector.y > 0.0 { 0.9 } else { 1.1 };
            let mut state = ui.write();
            let cursor = state.last_cursor;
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
        let mut ui = ui.clone();
        move |_| {
            let mut state = ui.write();
            if state.connecting.is_some() {
                state.connecting = None;
            } else {
                state.selected_node = None;
            }
        }
    };

    let handle_key = {
        let nodes_signal = nodes.clone();
        let mut ui_signal = ui.clone();
        move |evt: KeyboardEvent| {
            let mut handled = false;
            match evt.key() {
                Key::Delete | Key::Backspace => {
                    if let Some(selected) = {
                        let state = ui_signal.read();
                        state.selected_node.clone()
                    } {
                        delete_node(&selected, nodes_signal.clone(), ui_signal.clone());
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
                                frame_all_nodes(nodes_signal.clone(), ui_signal.clone());
                            } else if let Some(selected) = {
                                let state = ui_signal.read();
                                state.selected_node.clone()
                            } {
                                focus_on_node_by_id(
                                    &selected,
                                    nodes_signal.clone(),
                                    ui_signal.clone(),
                                );
                            }
                            handled = true;
                        }
                        "d" if shift => {
                            if let Some(selected) = {
                                let state = ui_signal.read();
                                state.selected_node.clone()
                            } {
                                duplicate_node(&selected, nodes_signal.clone(), ui_signal.clone());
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
        div {
            class: "app-shell",
            tabindex: "0",
            onkeydown: handle_key,
            div { class: "app-header",
                h1 { "Dioxus Dialog Editor" }
                div { class: "header-actions",
                    span { "Nodes: {snapshot_nodes.len()}" }
                    span { "Zoom: {zoom_display}" }
                }
            }
            div { class: "content",
                div {
                    class: "canvas",
                    onpointermove: handle_pointer_move,
                    onpointerup: stop_dragging.clone(),
                    onpointerleave: stop_dragging,
                    onclick: deselect_canvas,
                    onwheel: handle_wheel,
                    onpointerdown: {
                        let mut ui = ui.clone();
                        move |evt: PointerEvent| {
                            let button = pointer_button(&evt);
                            if button == Some(MouseButton::Auxiliary) {
                                let cursor = pointer_position(&evt);
                                let mut state = ui.write();
                                state.last_cursor = cursor;
                                state.panning = Some(PanState {
                                    pointer_start: cursor,
                                    pan_start: state.pan,
                                });
                            }
                        }
                    },
                    oncontextmenu: move |evt| evt.stop_propagation(),
                    style: format!("background-position: {grid_offset};", grid_offset = canvas_grid_offset),
                    div { class: "canvas-inner",
                        style: format!(
                            "width: {0}px; height: {0}px; transform: scale({1}) translate({2}px, {3}px);",
                            CANVAS_EXTENT,
                            snapshot_ui.zoom,
                            snapshot_ui.pan.x,
                            snapshot_ui.pan.y
                        ),
                        svg {
                            class: "connection-layer",
                            view_box: "0 0 {0} {0}",
                            width: CANVAS_EXTENT as f64,
                            height: CANVAS_EXTENT as f64,
                            {
                                connection_paths.iter().enumerate().map(|(idx, path)| {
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
                            },
                        },
                        {
                            snapshot_nodes.iter().map(|node_ref| {
                                let node = node_ref.clone();
                                let selected_id_current = selected_id.clone();
                                let connecting_state = connecting_snapshot.clone();
                                let is_selected = selected_id_current
                                    .as_ref()
                                    .is_some_and(|id| id == &node.id);
                                let is_connecting_source = match &connecting_state {
                                    Some(ConnectionSource::Output { node_id }) => node_id == &node.id,
                                    Some(ConnectionSource::Choice { node_id, .. }) => node_id == &node.id,
                                    None => false,
                                };
                                let disable_output_connect = matches!(
                                    &connecting_state,
                                    Some(ConnectionSource::Output { node_id }) if node_id == &node.id
                                );
                                let mut class_tokens = vec!["node-card".to_string()];
                                if is_selected {
                                    class_tokens.push("selected".into());
                                }
                                if is_connecting_source {
                                    class_tokens.push("connecting".into());
                                }
                                let class_attr = class_tokens.join(" ");
                                let node_style =
                                    format!("left: {}px; top: {}px;", node.position.x, node.position.y);

                                rsx! {
                                    div {
                                        key: "{node.id}",
                                        class: "{class_attr}",
                                        style: "{node_style}",
                                        onclick: {
                                            let mut ui_signal = ui.clone();
                                            let mut nodes_signal = nodes.clone();
                                            let node_id = node.id.clone();
                                            move |evt| {
                                                evt.stop_propagation();
                                                let mut state = ui_signal.write();
                                                if let Some(source) = state.connecting.clone() {
                                                    state.connecting = None;
                                                    state.selected_node = Some(node_id.clone());
                                                    drop(state);
                                                    let mut list = nodes_signal.write();
                                                    finalize_connection(&source, &node_id, &mut list);
                                                } else {
                                                    state.selected_node = Some(node_id.clone());
                                                }
                                            }
                                        },
                                        onpointerdown: {
                                            let mut ui_signal = ui.clone();
                                            let node_id = node.id.clone();
                                            move |evt: PointerEvent| {
                                                evt.stop_propagation();
                                                let cursor = pointer_position(&evt);
                                                let button = pointer_button(&evt);
                                                if button == Some(MouseButton::Primary) {
                                                    let mut state = ui_signal.write();
                                                    state.last_cursor = cursor;
                                                    state.dragging = Some(DragState {
                                                        node_id: node_id.clone(),
                                                        pointer_start: cursor,
                                                        node_start: node.position,
                                                    });
                                                } else if button == Some(MouseButton::Auxiliary) {
                                                    let mut state = ui_signal.write();
                                                    state.last_cursor = cursor;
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
                                            p { class: "node-speaker", "{speaker}" }
                                        }
                                        p { class: "node-preview", "{truncate_text(&node.text, 120)}" }
                                        div { class: "node-actions",
                                            button {
                                                onclick: {
                                                    let mut ui_signal = ui.clone();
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
                                            if node.kind == NodeKind::Choice {
                                                button {
                                                    onclick: {
                                                        let node_id = node.id.clone();
                                                        let nodes_signal = nodes.clone();
                                                        move |evt| {
                                                            evt.stop_propagation();
                                                            add_choice_option(&node_id, nodes_signal.clone());
                                                        }
                                                    },
                                                    "Add Choice"
                                                }
                                            }
                                        }
                                        if node.kind == NodeKind::Choice {
                                            div { class: "choice-list",
                                                {
                                                    node.choices.iter().enumerate().map(|(idx, choice)| {
                                                        let choice = choice.clone();
                                                        let node_id = node.id.clone();
                                                        let mut ui_signal = ui.clone();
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
                div { class: "sidebar",
                    // Keep canvas shortcuts from handling text edits in the inspector.
                    onkeydown: move |evt: KeyboardEvent| evt.stop_propagation(),
                    h2 { "Controls" }
                    div { class: "toolbar",
                        button { onclick: move |_| add_node(NodeKind::Start, nodes.clone()), "Start" }
                        button { onclick: move |_| add_node(NodeKind::Dialog, nodes.clone()), "Dialog" }
                        button { onclick: move |_| add_node(NodeKind::Choice, nodes.clone()), "Choice" }
                        button { onclick: move |_| add_node(NodeKind::End, nodes.clone()), "End" }
                    }
                    div { class: "canvas-controls",
                        button {
                            class: format!(
                                "toggle {}",
                                if snapshot_ui.snap_to_grid { "active" } else { "" }
                            ),
                            onclick: {
                                let mut ui = ui.clone();
                                move |_| {
                                    let mut state = ui.write();
                                    state.snap_to_grid = !state.snap_to_grid;
                                }
                            },
                            if snapshot_ui.snap_to_grid { "Snap: On" } else { "Snap: Off" }
                        }
                        button {
                            class: "secondary",
                            onclick: move |_| frame_all_nodes(nodes.clone(), ui.clone()),
                            "Frame All"
                        }
                    }
                    div { class: "search-panel",
                        label { "Quick Search" }
                        input {
                            r#type: "search",
                            placeholder: "Title, speaker, or text…",
                            value: "{search_query}",
                            oninput: move |evt: FormEvent| {
                                let mut state = ui.write();
                                state.search_query = evt.value();
                            },
                        }
                        if !search_results.is_empty() {
                            ul { class: "search-results",
                                {
                                    search_results.iter().map(|(id, title)| {
                                        let node_id = id.clone();
                                        let title_text = title.clone();
                                        let mut ui = ui.clone();
                                        let nodes = nodes.clone();
                                        rsx! {
                                            li {
                                                key: "{node_id}",
                                                onclick: move |_| {
                                                    {
                                                        let mut state = ui.write();
                                                        state.selected_node = Some(node_id.clone());
                                                    }
                                                    focus_on_node_by_id(&node_id, nodes.clone(), ui.clone());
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
                    { inspector_panel }
                    div { class: "export-section",
                        h3 { "Export JSON" }
                        textarea { readonly: true, rows: 10, value: "{export_json}" }
                        h4 { "Load JSON" }
                        textarea {
                            rows: 6,
                            placeholder: "Paste dialog JSON here",
                            value: "{import_value}",
                            oninput: move |evt: FormEvent| import_buffer.set(evt.value()),
                        }
                        button {
                            onclick: {
                                let mut ui = ui.clone();
                                move |_| {
                                    let data = import_buffer.read().clone();
                                    if let Ok(parsed) = serde_json::from_str::<Vec<DialogNode>>(&data) {
                                        nodes.set(parsed);
                                        let mut state = ui.write();
                                        state.selected_node = None;
                                        state.connecting = None;
                                        import_buffer.set(String::new());
                                    }
                                }
                            },
                            "Load"
                        }
                    }
                }
            }
        }
    }
}

fn add_node(kind: NodeKind, mut nodes: Signal<Vec<DialogNode>>) {
    let position = Point {
        x: 200.0 + nodes.read().len() as f32 * 40.0,
        y: 120.0 + nodes.read().len() as f32 * 30.0,
    };
    nodes.write().push(DialogNode::new(kind, position));
}

fn delete_node(id: &str, mut nodes: Signal<Vec<DialogNode>>, mut ui: Signal<EditorUiState>) {
    let mut list = nodes.write();
    list.retain(|n| n.id != id);
    for node in list.iter_mut() {
        node.outputs.retain(|target| target != id);
        for choice in &mut node.choices {
            if choice.target.as_deref() == Some(id) {
                choice.target = None;
            }
        }
    }
    drop(list);
    let mut state = ui.write();
    if state.selected_node.as_deref() == Some(id) {
        state.selected_node = None;
    }
    if state
        .connecting
        .as_ref()
        .is_some_and(|source| source.references(id))
    {
        state.connecting = None;
    }
}

fn duplicate_node(
    node_id: &str,
    mut nodes: Signal<Vec<DialogNode>>,
    mut ui: Signal<EditorUiState>,
) {
    let original = nodes.read().iter().find(|n| n.id == node_id).cloned();
    if let Some(mut clone) = original {
        clone.id = Uuid::new_v4().to_string();
        clone.title = format!("{} Copy", clone.title);
        clone.position.x += 80.0;
        clone.position.y += 60.0;
        for choice in &mut clone.choices {
            choice.id = Uuid::new_v4().to_string();
        }
        nodes.write().push(clone.clone());
        {
            let mut state = ui.write();
            state.selected_node = Some(clone.id.clone());
        }
        focus_on_node(&clone, ui);
    }
}

fn frame_all_nodes(nodes: Signal<Vec<DialogNode>>, mut ui: Signal<EditorUiState>) {
    let list = nodes.read();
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
    drop(list);
    let width = (max_x - min_x).max(1.0);
    let height = (max_y - min_y).max(1.0);
    let avail_w = (VIEWPORT_WIDTH - FRAME_MARGIN).max(240.0);
    let avail_h = (VIEWPORT_HEIGHT - FRAME_MARGIN).max(240.0);
    let zoom_x = (avail_w / width).min(2.5);
    let zoom_y = (avail_h / height).min(2.5);
    let new_zoom = zoom_x.min(zoom_y).clamp(0.3, 2.5);
    let center_x = min_x + width / 2.0;
    let center_y = min_y + height / 2.0;
    let mut state = ui.write();
    state.zoom = new_zoom;
    state.pan = Point {
        x: VIEWPORT_WIDTH * 0.5 - center_x * new_zoom,
        y: VIEWPORT_HEIGHT * 0.5 - center_y * new_zoom,
    };
}

fn focus_on_node(node: &DialogNode, mut ui: Signal<EditorUiState>) {
    let mut state = ui.write();
    let zoom = state.zoom;
    let target = Point {
        x: VIEWPORT_WIDTH * 0.35,
        y: VIEWPORT_HEIGHT * 0.3,
    };
    state.pan = Point {
        x: target.x - node.position.x * zoom,
        y: target.y - node.position.y * zoom,
    };
}

fn focus_on_node_by_id(node_id: &str, nodes: Signal<Vec<DialogNode>>, ui: Signal<EditorUiState>) {
    if let Some(node) = nodes.read().iter().find(|n| n.id == node_id).cloned() {
        focus_on_node(&node, ui);
    }
}

fn add_choice_option(node_id: &str, mut nodes: Signal<Vec<DialogNode>>) {
    if let Some(node) = nodes
        .write()
        .iter_mut()
        .find(|n| n.id == node_id && n.kind == NodeKind::Choice)
    {
        node.choices.push(ChoiceOption::new("New option"));
    }
}

fn remove_choice(node_id: &str, choice_id: &str, mut nodes: Signal<Vec<DialogNode>>) {
    if let Some(node) = nodes
        .write()
        .iter_mut()
        .find(|n| n.id == node_id && n.kind == NodeKind::Choice)
    {
        node.choices.retain(|c| c.id != choice_id);
    }
}

fn update_choice<F>(node_id: &str, choice_id: &str, mut nodes: Signal<Vec<DialogNode>>, mut f: F)
where
    F: FnMut(&mut ChoiceOption) + 'static,
{
    if let Some(node) = nodes
        .write()
        .iter_mut()
        .find(|n| n.id == node_id && n.kind == NodeKind::Choice)
    {
        if let Some(choice) = node.choices.iter_mut().find(|c| c.id == choice_id) {
            f(choice);
        }
    }
}

fn update_node_text<F>(node_id: &str, mut nodes: Signal<Vec<DialogNode>>, mut f: F)
where
    F: FnMut(&mut DialogNode) + 'static,
{
    if let Some(node) = nodes.write().iter_mut().find(|n| n.id == node_id) {
        f(node);
    }
}

fn finalize_connection(source: &ConnectionSource, target_id: &str, nodes: &mut Vec<DialogNode>) {
    match source {
        ConnectionSource::Output { node_id } => {
            if node_id == target_id {
                return;
            }
            if let Some(node) = nodes.iter_mut().find(|n| n.id == *node_id) {
                if !node.outputs.iter().any(|existing| existing == target_id) {
                    node.outputs.push(target_id.to_string());
                }
            }
        }
        ConnectionSource::Choice { node_id, choice_id } => {
            if node_id == target_id {
                return;
            }
            if let Some(node) = nodes.iter_mut().find(|n| n.id == *node_id) {
                if let Some(choice) = node.choices.iter_mut().find(|c| c.id == *choice_id) {
                    choice.target = Some(target_id.to_string());
                }
            }
        }
    }
}

fn compute_connection_paths(nodes: &[DialogNode]) -> Vec<ConnectionPath> {
    let mut paths = Vec::new();
    for node in nodes {
        for target in &node.outputs {
            if let Some(target_node) = nodes.iter().find(|n| n.id == *target) {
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
                if let Some(target_id) = &choice.target {
                    if let Some(target_node) = nodes.iter().find(|n| n.id == *target_id) {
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

fn snap_point(point: Point) -> Point {
    Point {
        x: (point.x / GRID_SIZE).round() * GRID_SIZE,
        y: (point.y / GRID_SIZE).round() * GRID_SIZE,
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

fn sample_dialog() -> Vec<DialogNode> {
    let mut start = DialogNode::with_id(
        "Start Node",
        NodeKind::Start,
        Point { x: 200.0, y: 80.0 },
        Some("Narrator".into()),
        "An adventurer approaches the village elder.".into(),
    );
    let mut greet = DialogNode::with_id(
        "Greeting",
        NodeKind::Dialog,
        Point { x: 520.0, y: 60.0 },
        Some("Elder Mira".into()),
        "Welcome, traveler. The woods whisper about your arrival.".into(),
    );
    let mut choice = DialogNode::with_id(
        "How to respond",
        NodeKind::Choice,
        Point { x: 900.0, y: 40.0 },
        Some("Player".into()),
        "How do you respond to Elder Mira?".into(),
    );
    choice.choices = vec![
        ChoiceOption {
            id: Uuid::new_v4().to_string(),
            label: "I come in peace.".into(),
            target: None,
        },
        ChoiceOption {
            id: Uuid::new_v4().to_string(),
            label: "Tell me about the whispers.".into(),
            target: None,
        },
        ChoiceOption {
            id: Uuid::new_v4().to_string(),
            label: "I only seek supplies.".into(),
            target: None,
        },
    ];

    let mut peace = DialogNode::with_id(
        "Peaceful Reply",
        NodeKind::Dialog,
        Point {
            x: 1250.0,
            y: -20.0,
        },
        Some("Elder Mira".into()),
        "Then you are welcome to share our fire tonight.".into(),
    );
    let mut lore = DialogNode::with_id(
        "Ask About Whispers",
        NodeKind::Dialog,
        Point {
            x: 1250.0,
            y: 140.0,
        },
        Some("Elder Mira".into()),
        "They speak of shadows returning to the ruins. We must be ready.".into(),
    );
    let mut supplies = DialogNode::with_id(
        "Request Supplies",
        NodeKind::Dialog,
        Point {
            x: 1250.0,
            y: 300.0,
        },
        Some("Elder Mira".into()),
        "Take what you need, but bring back news of what you find.".into(),
    );
    let end = DialogNode::with_id(
        "Farewell",
        NodeKind::End,
        Point {
            x: 1560.0,
            y: 140.0,
        },
        None,
        "The conversation ends and your quest begins.".into(),
    );

    start.outputs.push(greet.id.clone());
    greet.outputs.push(choice.id.clone());
    peace.outputs.push(end.id.clone());
    lore.outputs.push(end.id.clone());
    supplies.outputs.push(end.id.clone());

    choice.choices[0].target = Some(peace.id.clone());
    choice.choices[1].target = Some(lore.id.clone());
    choice.choices[2].target = Some(supplies.id.clone());

    vec![start, greet, choice, peace, lore, supplies, end]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DialogNode {
    pub id: String,
    pub title: String,
    pub kind: NodeKind,
    pub position: Point,
    #[serde(default)]
    pub speaker: Option<String>,
    pub text: String,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default)]
    pub choices: Vec<ChoiceOption>,
}

impl DialogNode {
    fn new(kind: NodeKind, position: Point) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            title: format!("{} {}", kind.label(), rand_suffix()),
            kind,
            position,
            speaker: None,
            text: String::new(),
            outputs: Vec::new(),
            choices: if kind == NodeKind::Choice {
                vec![ChoiceOption::new("Option A"), ChoiceOption::new("Option B")]
            } else {
                Vec::new()
            },
        }
    }

    fn with_id(
        title: impl Into<String>,
        kind: NodeKind,
        position: Point,
        speaker: Option<String>,
        text: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            title: title.into(),
            kind,
            position,
            speaker,
            text,
            outputs: Vec::new(),
            choices: if kind == NodeKind::Choice {
                vec![ChoiceOption::new("Option A")]
            } else {
                Vec::new()
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ChoiceOption {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub target: Option<String>,
}

impl ChoiceOption {
    fn new(label: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            label: label.into(),
            target: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default, PartialEq)]
struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
struct EditorUiState {
    selected_node: Option<String>,
    dragging: Option<DragState>,
    panning: Option<PanState>,
    connecting: Option<ConnectionSource>,
    pan: Point,
    zoom: f32,
    last_cursor: Point,
    search_query: String,
    snap_to_grid: bool,
}

impl Default for EditorUiState {
    fn default() -> Self {
        Self {
            selected_node: None,
            dragging: None,
            panning: None,
            connecting: None,
            pan: Point { x: 80.0, y: 80.0 },
            zoom: 1.0,
            last_cursor: Point { x: 0.0, y: 0.0 },
            search_query: String::new(),
            snap_to_grid: false,
        }
    }
}

#[derive(Clone, Debug)]
struct DragState {
    node_id: String,
    pointer_start: Point,
    node_start: Point,
}

#[derive(Clone, Debug)]
struct PanState {
    pointer_start: Point,
    pan_start: Point,
}

#[derive(Clone, Debug, PartialEq)]
enum ConnectionSource {
    Output { node_id: String },
    Choice { node_id: String, choice_id: String },
}

impl ConnectionSource {
    fn references(&self, node_id: &str) -> bool {
        match self {
            ConnectionSource::Output { node_id: source } => source == node_id,
            ConnectionSource::Choice {
                node_id: source, ..
            } => source == node_id,
        }
    }
}

#[derive(Clone, Debug)]
struct ConnectionPath {
    start: Point,
    end: Point,
    color: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
enum NodeKind {
    Start,
    Dialog,
    Choice,
    End,
}

impl NodeKind {
    fn color(&self) -> &'static str {
        match self {
            NodeKind::Start => "#22c55e",
            NodeKind::Dialog => "#3b82f6",
            NodeKind::Choice => "#facc15",
            NodeKind::End => "#ef4444",
        }
    }

    fn label(&self) -> &'static str {
        match self {
            NodeKind::Start => "Start",
            NodeKind::Dialog => "Dialog",
            NodeKind::Choice => "Choice",
            NodeKind::End => "End",
        }
    }

    fn class_name(&self) -> &'static str {
        match self {
            NodeKind::Start => "start",
            NodeKind::Dialog => "dialog",
            NodeKind::Choice => "choice",
            NodeKind::End => "end",
        }
    }
}

fn rand_suffix() -> u32 {
    (Uuid::new_v4().as_u128() & 0xffff) as u32
}

const STYLE: &str = r#"
:root {
    font-family: 'Inter', sans-serif;
    color: #e5e7eb;
    background-color: #0f172a;
}

* {
    box-sizing: border-box;
}

body, html, .app-shell {
    margin: 0;
    height: 100%;
}

.app-shell {
    display: flex;
    flex-direction: column;
    background: #0f172a;
    outline: none;
}

.app-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.75rem 1.5rem;
    background: #111b30;
    border-bottom: 1px solid #1f2937;
}

.content {
    display: flex;
    flex: 1;
    overflow: hidden;
}

.canvas {
    flex: 1;
    position: relative;
    background: #0b1121;
    background-image:
        linear-gradient(rgba(255, 255, 255, 0.04) 1px, transparent 1px),
        linear-gradient(90deg, rgba(255, 255, 255, 0.04) 1px, transparent 1px);
    background-size: 50px 50px;
    cursor: grab;
}

.canvas-inner {
    position: absolute;
    top: 0;
    left: 0;
    transform-origin: 0 0;
}

.connection-layer {
    position: absolute;
    top: 0;
    left: 0;
    pointer-events: none;
}

.node-card {
    position: absolute;
    width: 240px;
    min-height: 150px;
    padding: 0.75rem;
    border-radius: 0.6rem;
    background: rgba(15, 23, 42, 0.92);
    border: 1px solid rgba(148, 163, 184, 0.2);
    box-shadow: 0 10px 40px rgba(0, 0, 0, 0.4);
    color: #f8fafc;
    user-select: none;
}

.node-card:hover {
    border-color: rgba(255, 255, 255, 0.3);
}

.node-card.selected {
    border-color: #f97316;
    box-shadow: 0 0 0 2px rgba(249, 115, 22, 0.4);
}

.node-card.connecting {
    border-color: #fde047;
    box-shadow: 0 0 0 2px rgba(250, 204, 21, 0.3);
}

.node-header {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    margin-bottom: 0.25rem;
}

.node-kind {
    display: inline-flex;
    align-items: center;
    padding: 0.1rem 0.35rem;
    border-radius: 999px;
    font-size: 0.75rem;
    font-weight: 600;
}

.node-kind.start { background: rgba(34, 197, 94, 0.2); color: #4ade80; }
.node-kind.dialog { background: rgba(59, 130, 246, 0.2); color: #93c5fd; }
.node-kind.choice { background: rgba(250, 204, 21, 0.25); color: #fde047; }
.node-kind.end { background: rgba(239, 68, 68, 0.2); color: #fca5a5; }

.node-speaker {
    margin: 0;
    color: #cbd5f5;
    font-size: 0.85rem;
}

.node-preview {
    color: #c7d2fe;
    font-size: 0.85rem;
    min-height: 3rem;
}

.node-actions {
    display: flex;
    gap: 0.4rem;
    margin-top: 0.5rem;
}

.choice-list {
    margin-top: 0.5rem;
    background: rgba(15, 23, 42, 0.4);
    border-radius: 0.5rem;
    padding: 0.4rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
}

.choice-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    font-size: 0.75rem;
}

.choice-target.none {
    color: #f87171;
}

.sidebar {
    width: 360px;
    background: #111827;
    border-left: 1px solid #1f2937;
    padding: 1rem;
    overflow-y: auto;
}

.toolbar {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.5rem;
    margin-bottom: 1rem;
}

.canvas-controls {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-bottom: 1rem;
}

.search-panel {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin-bottom: 1rem;
}

.search-panel input {
    margin-bottom: 0;
}

.search-results {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
}

.search-results li {
    padding: 0.35rem 0.5rem;
    border-radius: 0.4rem;
    background: rgba(148, 163, 184, 0.08);
    cursor: pointer;
    font-size: 0.85rem;
}

.search-results li:hover {
    background: rgba(147, 197, 253, 0.2);
}

.search-empty {
    margin: 0;
    font-size: 0.8rem;
    color: #9ca3af;
}

button {
    border: none;
    border-radius: 0.4rem;
    padding: 0.45rem 0.75rem;
    font-weight: 600;
    background: #1d4ed8;
    color: white;
    cursor: pointer;
}

button:hover {
    background: #2563eb;
}

button.secondary {
    background: #475569;
}

button.secondary:hover {
    background: #64748b;
}

button.toggle {
    background: #1e293b;
    border: 1px solid #334155;
}

button.toggle.active {
    background: #0ea5e9;
    border-color: #38bdf8;
}

button.ghost {
    background: transparent;
    border: 1px dashed #334155;
    color: #cbd5f5;
}

button.ghost:hover {
    border-color: #f8fafc;
    color: #f8fafc;
}

button.danger {
    background: #dc2626;
}

button.danger:hover {
    background: #ef4444;
}

input, textarea {
    width: 100%;
    padding: 0.5rem;
    border-radius: 0.4rem;
    border: 1px solid #334155;
    background: #0f172a;
    color: #f8fafc;
    margin-bottom: 0.75rem;
    font-family: inherit;
}

.export-section textarea {
    font-family: 'JetBrains Mono', monospace;
    font-size: 0.85rem;
}

.placeholder {
    color: #94a3b8;
    font-style: italic;
}

.header-actions {
    display: flex;
    gap: 1rem;
    color: #94a3b8;
}

.inspector-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.5rem;
}

.inspector-choice-editor {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    margin-top: 0.75rem;
    padding: 0.75rem;
    background: rgba(15, 23, 42, 0.65);
    border-radius: 0.6rem;
}

.inspector-choice-editor > button {
    width: 100%;
}

.inspector-choice-row {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
}
"#;
