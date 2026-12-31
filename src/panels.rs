//! Authoring panels and read-only play view.
use super::{EditorUiState, frame_all_nodes};
use crate::{draft::Draft, model::*, play, rules, twee};
use dioxus::prelude::*;

#[component]
pub(super) fn Player(
    nodes: Vec<DialogNode>,
    guide: Option<Vec<usize>>,
    on_exit: EventHandler<()>,
) -> Element {
    let story = play::Story::new(&nodes);
    let start = story.start;
    let mut step = use_signal(|| 0usize);
    let expected = guide.as_ref().and_then(|g| g.get(*step.read())).copied();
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
                            step.set(0);
                        },
                        "Restart"
                    }
                    button { onclick: move |_| on_exit.call(()), "Back to editor" }
                }
            }
            main {
                if expected.is_some() {
                    p { class: "finish", "Replay · follow the highlighted reply." }
                }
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
                            if let Some(profile) = nodes[0].cast.get(speaker) {
                                h2 { color: profile.color.clone(),
                                    if let Some(pic) = &profile.portrait {
                                        img { src: pic.clone(), alt: "" }
                                    }
                                    "{speaker}"
                                }
                            } else {
                                h2 { "{speaker}" }
                            }
                        }
                        p { "{nodes[i].text}" }
                        if nodes[i].kind == NodeKind::End {
                            strong { class: "finish", "End of dialogue" }
                        } else if story.routes[i].iter().all(|r| r.target.is_none() || !r.rules.visible(&live)) {
                            strong { class: "warning", "Dead end · no valid next step" }
                        }
                        for (j , route) in story.routes[i].iter().enumerate().filter(|(_, r)| r.rules.visible(&live)) {
                            if let Some(target) = route.target {
                                button {
                                    class: if expected == Some(j) { "guided" } else { "" },
                                    disabled: expected.is_some_and(|x| x != j),
                                    onclick: {
                                        let rules = route.rules.clone();
                                        move |_| {
                                            rules.apply(&mut values.write());
                                            step += 1;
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

#[component]
pub(super) fn Welcome(new_draft: bool, on_pick: EventHandler<Option<usize>>) -> Element {
    rsx! {
        main { class: "library",
            div { class: "shelf",
                small { "DIALOG EDITOR  /  STORY LIBRARY" }
                h1 { "Where does it lead?" }
                p { "Start with a blank canvas or open a short story to explore its choices." }
                div { class: "books",
                    for (index , (title , genre , description)) in crate::library::BOOKS.iter().enumerate() {
                        button {
                            class: "book",
                            onclick: move |_| on_pick.call(Some(index)),
                            svg {
                                view_box: "0 0 320 180",
                                "aria-hidden": "true",
                                if index == 0 {
                                    circle {
                                        cx: "215",
                                        cy: "78",
                                        r: "52",
                                        fill: "#ffe5ac",
                                    }
                                    path {
                                        d: "M0 133 Q90 118 206 137 T320 134 V180 H0 Z M104 132 L117 54 H144 L158 132 M109 52 L130 27 151 52 Z",
                                        fill: "#173546",
                                    }
                                    path {
                                        d: "M116 69 L0 85 V39 L116 58 M144 69 L280 92 V37 L144 58",
                                        fill: "#fff3c9",
                                        opacity: ".66",
                                    }
                                    path {
                                        d: "M75 150 h145 M119 160 h67 M215 145 h35",
                                        stroke: "#79b9b5",
                                        stroke_width: "3",
                                    }
                                } else if index == 1 {
                                    circle {
                                        cx: "160",
                                        cy: "87",
                                        r: "71",
                                        fill: "#f1b880",
                                    }
                                    path {
                                        d: "M50 140 H270 M70 139 V92 Q70 80 82 80 H107 Q119 80 119 92 V139 M128 140 V66 Q128 52 142 52 H178 Q192 52 192 66 V140 M202 140 V95 Q202 81 216 81 H236 Q250 81 250 95 V140",
                                        fill: "#344c43",
                                        stroke: "#344c43",
                                        stroke_width: "5",
                                    }
                                    path {
                                        d: "M76 72 H113 M135 43 H185 M208 72 H244",
                                        stroke: "#344c43",
                                        stroke_width: "9",
                                    }
                                    circle {
                                        cx: "160",
                                        cy: "95",
                                        r: "19",
                                        fill: "#fbe4ac",
                                    }
                                    path {
                                        d: "M160 82 v14 l10 6",
                                        stroke: "#754f40",
                                        stroke_width: "3",
                                        fill: "none",
                                    }
                                } else {
                                    circle {
                                        cx: "77",
                                        cy: "86",
                                        r: "41",
                                        fill: "#fff2c8",
                                    }
                                    path {
                                        d: "M0 128 Q53 82 162 135 T320 84 V180 H0",
                                        fill: "#87546a",
                                    }
                                    path {
                                        d: "M68 147 V114 Q68 82 96 82 H320 V147 M13 157 H320",
                                        stroke: "#352b49",
                                        stroke_width: "7",
                                        fill: "#352b49",
                                    }
                                    path {
                                        d: "M86 105 H113 M129 105 H156 M172 105 H199 M215 105 H242 M258 105 H285",
                                        stroke: "#ffd399",
                                        stroke_width: "17",
                                    }
                                    path {
                                        d: "M135 76 V20 M138 42 H320 M238 78 V19",
                                        stroke: "#352b49",
                                        stroke_width: "4",
                                    }
                                }
                            }
                            div {
                                small { "{genre}" }
                                h2 { "{title}" }
                                p { "{description}" }
                                strong { "Open story →" }
                            }
                        }
                    }
                }
                div { class: "shelf-actions",
                    button { onclick: move |_| on_pick.call(Some(3)), "Blank canvas" }
                    button { class: "ghost", onclick: move |_| on_pick.call(None),
                        if new_draft {
                            "Explore editor"
                        } else {
                            "Return to draft"
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn LiveCheck(
    nodes: Signal<Draft>,
    on_jump: EventHandler<usize>,
    on_play: EventHandler<()>,
) -> Element {
    let mut expanded = use_signal(|| false);
    let mut shown = use_signal(|| 10usize);
    // Only graph writes invalidate this component, not cursor movement.
    let draft = nodes.read();
    let graph = draft.nodes();
    let audit = crate::check::inspect(graph);
    let count = audit.findings.len();
    rsx! {
        div { class: "live-check",
            button {
                class: "audit-toggle",
                aria_expanded: *expanded.read(),
                onclick: move |_| expanded.toggle(),
                "Story check"
                span { "{count} findings" }
            }
            if *expanded.read() {
                if graph.is_empty() {
                    p { "Add a Start node to begin." }
                }
                if audit.partial {
                    p { class: "warning", "State limit reached. Some branches remain unverified." }
                }
                if count == 0 && !graph.is_empty() && !audit.partial {
                    p { class: "finish", "No problems found." }
                }
                div { class: "findings",
                    for finding in audit.findings.iter().take(*shown.read()) {
                        button {
                            class: "finding",
                            onclick: {
                                let node = finding.node;
                                move |_| {
                                    expanded.set(false);
                                    on_jump.call(node);
                                }
                            },
                            strong { "{graph[finding.node].title}" }
                            span { "{finding.message}" }
                        }
                    }
                    if count > *shown.read() {
                        button { onclick: move |_| shown += 20, "Show more findings" }
                    }
                }
                button { class: "run-paths", onclick: move |_| on_play.call(()), "Play every path" }
            }
        }
    }
}

#[component]
pub(super) fn Checks(
    nodes: Vec<DialogNode>,
    on_exit: EventHandler<()>,
    on_replay: EventHandler<Vec<usize>>,
    on_jump: EventHandler<usize>,
) -> Element {
    let audit = use_hook(|| std::rc::Rc::new(crate::check::inspect(&nodes)));
    let mut page = use_signal(|| 0usize);
    let mut shown = use_signal(|| 10usize);
    let first = *page.read() * 20;
    let graph = use_hook(|| std::rc::Rc::new(nodes.clone()));
    let mut limit = use_signal(|| crate::check::DEFAULT_STEPS.to_string());
    let mut report = use_signal(|| audit.play(&nodes, crate::check::DEFAULT_STEPS));
    let requested = limit
        .read()
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=100_000).contains(n));
    let words = crate::analysis::words(&nodes);
    let ending_ids = nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| (n.kind == NodeKind::End).then_some(i))
        .collect::<Vec<_>>();
    let run = report.read();
    rsx! {
        div { class: "player report",
            header { class: "app-header",
                h1 { "Story check" }
                button { onclick: move |_| on_exit.call(()), "Back to editor" }
            }
            main {
                h2 { "{words} words · {run.endings.len()} endings" }
                div { class: "runner",
                    label {
                        "Step limit"
                        input {
                            aria_label: "Step limit",
                            r#type: "number",
                            min: "1",
                            max: "100000",
                            value: "{limit}",
                            oninput: move |e| limit.set(e.value()),
                        }
                    }
                    button {
                        disabled: requested.is_none(),
                        onclick: move |_| {
                            if let Some(n) = requested {
                                page.set(0);
                                shown.set(10);
                                report.set(audit.play(&graph, n));
                            }
                        },
                        "Play every path"
                    }
                }
                if requested.is_none() {
                    p { class: "warning", "Choose 1 to 100,000 steps." }
                }
                div { role: "status", class: "coverage",
                    strong { "Reached {run.reached} of {run.endings.len()} endings" }
                    if run.limited || run.cycles {
                        p { class: "warning", "checked {run.checked} paths, more exist" }
                    } else {
                        p { "checked {run.checked} paths" }
                    }
                    small { "{run.steps} steps · one per scene visit" }
                    if run.limited {
                        p { "Limit reached. Unseen endings may still be reachable." }
                    }
                    if run.cycles {
                        p { "A repeated scene with the same condition values stops that branch." }
                    }
                }
                p { "Timing includes dialogue and selected replies at 200 words per minute." }
                if run.endings.is_empty() {
                    p { class: "warning", "Add an End node to finish the story." }
                }
                if run.endings.len() > 20 {
                    div { class: "runner",
                        button { disabled: first == 0, onclick: move |_| page -= 1, "Previous" }
                        span { "{first+1}–{(first+20).min(run.endings.len())}" }
                        button {
                            disabled: first + 20 >= run.endings.len(),
                            onclick: move |_| page += 1,
                            "Next"
                        }
                    }
                }
                for (index , (title , paths)) in run.endings.iter().enumerate().skip(first).take(20) {
                    section {
                        h3 { "{title}" }
                        if paths.is_empty() {
                            button {
                                class: "finding",
                                onclick: {
                                    let node = ending_ids[index];
                                    move |_| on_jump.call(node)
                                },
                                if run.limited {
                                    "No path found yet · Open node"
                                } else {
                                    "Unreachable from Start · Open node"
                                }
                            }
                        }
                        for path in paths.iter().take(*shown.read()).map(|p| run.route(&nodes, p)) {
                            p { "{path.text}" }
                            button {
                                class: "secondary",
                                onclick: {
                                    let choices = path.choices.clone();
                                    move |_| on_replay.call(choices.clone())
                                },
                                "Replay route"
                            }
                        }
                        if paths.len() > *shown.read() {
                            button { onclick: move |_| shown += 10,
                                "Show more routes ({paths.len()} total)"
                            }
                        }
                    }
                }
                section {
                    h3 { "Choices that never appear" }
                    if run.hidden.is_empty() {
                        if run.limited {
                            p { "No additional conclusions from this run." }
                        } else {
                            p { "None found." }
                        }
                    }
                    if run.hidden.len() > *shown.read() {
                        button { onclick: move |_| shown += 10, "Show more choices" }
                    }
                    for choice in run.hidden.iter().take(*shown.read()) {
                        button {
                            class: "finding",
                            onclick: {
                                let node = choice.node;
                                move |_| on_jump.call(node)
                            },
                            strong { "{nodes[choice.node].title}" }
                            span { "{choice.message}" }
                        }
                    }
                }
            }
        }
    }
}

async fn thumbnail(file: &dioxus::html::FileData) -> Result<String, wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    use web_sys::{Blob, CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, Url};
    if file.size() > 20_000_000 {
        return Err("Image too large".into());
    }
    let bytes = file.read_bytes().await.map_err(|_| "File read failed")?;
    if !(bytes.starts_with(b"\xff\xd8\xff")
        || bytes.starts_with(b"\x89PNG")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")))
    {
        return Err("Unsupported format".into());
    }
    let data = js_sys::Uint8Array::from(bytes.as_ref());
    let blob = Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&data))?;
    let image = HtmlImageElement::new()?;
    let url = Url::create_object_url_with_blob(&blob)?;
    image.set_src(&url);
    let loaded = wasm_bindgen_futures::JsFuture::from(image.decode()).await;
    Url::revoke_object_url(&url)?;
    loaded?;
    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .ok_or("No document")?
        .create_element("canvas")?
        .dyn_into::<HtmlCanvasElement>()?;
    canvas.set_width(192);
    canvas.set_height(192);
    let ctx = canvas
        .get_context("2d")?
        .ok_or("Canvas unavailable")?
        .dyn_into::<CanvasRenderingContext2d>()?;
    let (w, h) = (image.natural_width() as f64, image.natural_height() as f64);
    let s = w.min(h);
    ctx.draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
        &image,
        (w - s) / 2.,
        (h - s) / 2.,
        s,
        s,
        0.,
        0.,
        192.,
        192.,
    )?;
    canvas.to_data_url()
}

#[component]
pub(super) fn SpeakerEditor(mut nodes: Signal<Draft>, name: String) -> Element {
    let mut error = use_signal(|| false);
    let draft = nodes.read();
    let Some(owner) = draft.nodes().first() else {
        return rsx! {};
    };
    let id = owner.id.clone();
    let profile = owner.cast.get(&name).cloned().unwrap_or_default();
    let color_name = name.clone();
    let remove_name = name.clone();
    rsx! {
        details { class: "cast",
            summary { "Speaker style · {name}" }
            label { "Colour" }
            input {
                r#type: "color",
                aria_label: "Speaker colour",
                value: profile.color,
                onchange: move |e| {
                    nodes
                        .write()
                        .edit(|g| {
                            g.0[0].cast.entry(color_name.clone()).or_default().color = e.value();
                        })
                },
            }
            label { "Portrait · PNG, JPEG or WebP" }
            input {
                r#type: "file",
                aria_label: "Portrait",
                accept: "image/png,image/jpeg,image/webp",
                onchange: move |e| {
                    let name = name.clone();
                    let id = id.clone();
                    async move {
                        if let Some(file) = e.files().first() {
                            match thumbnail(file).await {
                                Ok(pic) => {
                                    error.set(false);
                                    nodes
                                        .write()
                                        .edit(|g| {
                                            if let Some(first) = g.0.first_mut().filter(|n| n.id == id)
                                            {
                                                first.cast.entry(name).or_default().portrait = Some(pic);
                                            }
                                        });
                                }
                                Err(_) => error.set(true),
                            }
                        }
                    }
                },
            }
            if *error.read() {
                small { class: "warning", "Choose a PNG, JPEG or WebP up to 20 MB." }
            }
            if let Some(pic) = profile.portrait {
                img { src: pic, alt: "Portrait preview" }
                button {
                    class: "secondary",
                    onclick: move |_| {
                        nodes
                            .write()
                            .edit(|g| {
                                g.0[0].cast.entry(remove_name.clone()).or_default().portrait = None;
                            })
                    },
                    "Remove portrait"
                }
            }
        }
    }
}

#[component]
pub(super) fn SourceExport(nodes: Signal<Draft>) -> Element {
    let mut error = use_signal(String::new);
    let mut download = move |ink: bool| {
        let draft = nodes.read();
        let (name, source) = if ink {
            ("story.ink", crate::interchange::ink(draft.nodes()))
        } else {
            ("story.twee", crate::interchange::twee(draft.nodes()))
        };
        match source {
            Err(reason) => error.set(reason),
            Ok(text) => {
                if crate::export::save(&text, name, "text/plain").is_err() {
                    error.set("Download unavailable. Check browser permissions.".into());
                } else {
                    error.set(String::new());
                }
            }
        }
    };
    rsx! {
        details { class: "variables sources",
            summary { "Export Ink or Twee" }
            p {
                "Both flatten speaker names into dialogue. Keep JSON for layout, IDs, portraits, colours and exact rules. Reader themes and progress stay in HTML."
            }
            p {
                "Ink preserves branches, conditions and effects. It uses generated knots, prefixes variables with v_, and ends at dead ends. Numbers and whitespace may differ."
            }
            button { onclick: move |_| download(true), "Export Ink" }
            p {
                "Twee saves plain passages and links only. Every choice is visible, without variables, conditions or effects."
            }
            button { onclick: move |_| download(false), "Export Twee" }
            if !error.read().is_empty() {
                p { role: "alert", "{error}" }
            }
        }
    }
}
