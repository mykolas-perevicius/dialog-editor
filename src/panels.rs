//! Authoring panels and read-only play view.
use super::{EditorUiState, frame_all_nodes};
use crate::{draft::Draft, model::*, play, rules, twee};
use dioxus::prelude::*;

#[component]
pub(super) fn Player(nodes: Vec<DialogNode>, on_exit: EventHandler<()>) -> Element {
    let story = play::Story::new(&nodes);
    let start = story.start;
    let mut current = use_signal(|| start);
    let mut values = use_signal(|| story.initial.clone());
    let initial = story.initial.clone();
    let live = values.read().clone();
    rsx! {
        div { class: "player",
            header { class: "app-header",
                h1 { "Play dialogue" }
                div { class: "header-actions",
                    button {
                        class: "secondary",
                        disabled: start.is_none(),
                        onclick: move |_| {
                            values.set(initial.clone());
                            current.set(start);
                        },
                        "Restart"
                    }
                    button { onclick: move |_| on_exit.call(()), "Back to editor" }
                }
            }
            main {
                if !live.is_empty() {
                    div { class: "live-values",
                        for (name , value) in &live {
                            span { "{name} = {value}" }
                        }
                    }
                }
                if let Some(i) = *current.read() {
                    article {
                        div { class: "node-header",
                            span { class: "node-kind {nodes[i].kind.class_name()}",
                                "{nodes[i].kind.label()}"
                            }
                            strong { "{nodes[i].title}" }
                        }
                        if let Some(speaker) = &nodes[i].speaker {
                            h2 { "{speaker}" }
                        }
                        p { "{nodes[i].text}" }
                        if nodes[i].kind == NodeKind::End {
                            strong { class: "finish", "End of dialogue" }
                        } else if story.routes[i].iter().all(|r| r.target.is_none() || !r.rules.visible(&live)) {
                            strong { class: "warning", "Dead end · no valid next step" }
                        }
                        for route in story.routes[i].iter().filter(|r| r.rules.visible(&live)) {
                            if let Some(target) = route.target {
                                button {
                                    onclick: {
                                        let rules = route.rules.clone();
                                        move |_| {
                                            rules.apply(&mut values.write());
                                            current.set(Some(target));
                                        }
                                    },
                                    "{route.label}"
                                }
                            } else {
                                button { disabled: true, "{route.label} · missing target" }
                            }
                        }
                    }
                }
                section { class: "checks",
                    if story.warnings.is_empty() {
                        span { class: "finish", "All nodes have a path from Start and a route to End" }
                    } else {
                        h3 { "Dialogue checks ({story.warnings.len()})" }
                        for issue in &story.warnings {
                            p { class: "warning", "{issue}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn VariablesPanel(mut nodes: Signal<Draft>) -> Element {
    let mut name = use_signal(String::new);
    let mut input = use_signal(|| "0".to_string());
    let mut error = use_signal(String::new);
    let graph = nodes.read();
    let Some(first) = graph.nodes().first() else {
        return rsx! {};
    };
    let vars = &first.variables;
    rsx! {
        details { class: "variables",
            summary { "Variables ({vars.len()})" }
            p { "Set a starting number, true or false. Tap a value to edit it." }
            for (key , value) in vars {
                div { class: "var-row",
                    button {
                        class: "secondary",
                        onclick: {
                            let key = key.clone();
                            let value = value.to_string();
                            move |_| {
                                name.set(key.clone());
                                input.set(value.clone());
                            }
                        },
                        "{key} = {value}"
                    }
                    button {
                        class: "ghost",
                        onclick: {
                            let key = key.clone();
                            move |_| {
                                nodes
                                    .write()
                                    .edit(|g| {
                                        g.0[0].variables.remove(&key);
                                    })
                            }
                        },
                        "Remove"
                    }
                }
            }
            div { class: "var-row",
                input {
                    placeholder: "Name",
                    aria_label: "Variable name",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                }
                input {
                    placeholder: "Initial value",
                    aria_label: "Initial value",
                    value: "{input}",
                    oninput: move |e| input.set(e.value()),
                }
            }
            button {
                onclick: move |_| {
                    let key = name.read().trim().to_owned();
                    match rules::variable(&key, &input.read()) {
                        Err(e) => error.set(e),
                        Ok(value) => {
                            nodes
                                .write()
                                .edit(|g| {
                                    g.0[0].variables.insert(key, value);
                                });
                            error.set(String::new());
                            name.set(String::new());
                        }
                    }
                },
                "Set variable"
            }
            if !error.read().is_empty() {
                small { class: "warning", "{error}" }
            }
        }
    }
}

#[component]
pub(super) fn RuleFields(
    mut nodes: Signal<Draft>,
    node_id: String,
    choice: ChoiceOption,
) -> Element {
    let id = node_id.clone();
    let choice_id = choice.id.clone();
    let draft = nodes.read();
    let Some(owner) = draft.nodes().first() else {
        return rsx! {};
    };
    let validation = rules::Rules::compile(&choice.condition, &choice.effect, &owner.variables);
    rsx! {
        label { "Show if" }
        input {
            aria_label: "Show if",
            placeholder: "coins >= 2",
            value: "{choice.condition}",
            oninput: move |e| {
                nodes
                    .write()
                    .edit(|g| {
                        g.update(
                            &node_id,
                            |n| {
                                if let Some(c) = n.choices.iter_mut().find(|c| c.id == choice_id)
                                {
                                    c.condition = e.value();
                                }
                            },
                        )
                    });
            },
        }
        label { "On choice" }
        input {
            aria_label: "On choice",
            placeholder: "coins -= 2, key = true",
            value: "{choice.effect}",
            oninput: move |e| {
                nodes
                    .write()
                    .edit(|g| {
                        g.update(
                            &id,
                            |n| {
                                if let Some(c) = n.choices.iter_mut().find(|c| c.id == choice.id)
                                {
                                    c.effect = e.value();
                                }
                            },
                        )
                    });
            },
        }
        if let Err(error) = validation {
            small { class: "warning", "{error}" }
        }
    }
}

#[component]
pub(super) fn TweeImport(mut nodes: Signal<Draft>, mut ui: Signal<EditorUiState>) -> Element {
    let mut source = use_signal(String::new);
    let mut preview = use_signal(|| None::<twee::Preview>);
    let mut error = use_signal(String::new);
    let report = preview.read();
    rsx! {
        details { class: "variables twee",
            summary { "Import Twee" }
            p {
                "Open a .twee file or paste passages. Put links like [[Go->Harbor]] on their own lines."
            }
            input {
                r#type: "file",
                accept: ".twee,.tw,.txt",
                onchange: move |event| async move {
                    if let Some(file) = event.files().first() {
                        preview.set(None);
                        error.set(String::new());
                        match file.read_string().await {
                            Ok(text) => source.set(text),
                            Err(_) => error.set("Could not read the file.".into()),
                        }
                    }
                },
            }
            textarea {
                rows: 6,
                placeholder: ":: Start",
                value: "{source}",
                oninput: move |e| {
                    source.set(e.value());
                    preview.set(None);
                    error.set(String::new());
                },
            }
            button { onclick: move |_| preview.set(Some(twee::parse(&source.read()))),
                "Preview import"
            }
            if !error.read().is_empty() {
                p { class: "warning", "{error}" }
            }
            if let Some(p) = report.as_ref() {
                h4 { "{p.graph.0.len().saturating_sub(1)} passages · Import report" }
                if p.notes.is_empty() {
                    p { "Nothing skipped." }
                }
                ul {
                    for note in &p.notes {
                        li { "{note}" }
                    }
                }
                if !p.graph.0.is_empty() {
                    button {
                        onclick: move |_| {
                            let graph = preview.read().as_ref().unwrap().graph.clone();
                            nodes.write().edit(|g| *g = graph);
                            ui.set(EditorUiState::default());
                            frame_all_nodes(nodes, ui);
                            preview.set(None);
                        },
                        "Replace draft with Twee"
                    }
                }
            }
        }
    }
}
