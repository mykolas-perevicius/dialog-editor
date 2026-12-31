//! Export source code from parsed rules, never from unchecked expressions.
use crate::{
    model::*,
    play::Story,
    rules::{self, Operation},
};
use std::fmt::Write;

fn literal(text: &str) -> String {
    // A line of dialogue must never be interpreted as an Ink directive.
    let trimmed = text.trim_start();
    let mut out = text[..text.len() - trimmed.len()].to_string();
    if ["INCLUDE", "VAR", "LIST", "CONST", "TODO"]
        .iter()
        .any(|word| trimmed.starts_with(word))
    {
        out.push('\\');
    }
    for c in trimmed.chars() {
        if "\\{}[]|#~*+-><=/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn operation(op: &Operation) -> String {
    format!("v_{} {} {}", op.name, op.op, op.value)
}

fn narration(n: &DialogNode) -> String {
    match n.speaker.as_deref() {
        Some(name) if !name.is_empty() => {
            format!("{}: {}", name.replace(['\n', '\r'], " "), n.text)
        }
        _ => n.text.clone(),
    }
}

fn prepare(nodes: &[DialogNode]) -> Result<(Story, usize), String> {
    let story = Story::new(nodes);
    let start = story.start.ok_or("Add a Start node before exporting.")?;
    for (i, routes) in story.routes.iter().enumerate() {
        if routes.iter().any(|r| r.target.is_none()) {
            return Err(format!(
                "Repair links and rules on “{}” before export.",
                nodes[i].title
            ));
        }
    }
    Ok((story, start))
}

pub fn ink(nodes: &[DialogNode]) -> Result<String, String> {
    let (story, start) = prepare(nodes)?;
    let mut out = String::new();
    for (name, value) in &story.initial {
        rules::variable(name, &value.to_string())?;
        writeln!(out, "VAR v_{name} = {value}").unwrap();
    }
    writeln!(out, "-> scene_{start}").unwrap();
    for (i, n) in nodes.iter().enumerate() {
        writeln!(out, "\n=== scene_{i} ===").unwrap();
        for line in narration(n).replace('\r', "").lines() {
            writeln!(out, "{}", literal(line)).unwrap();
        }
        let routes = &story.routes[i];
        if routes.is_empty() {
            out.push_str("-> END\n");
            continue;
        }
        if n.kind != NodeKind::Choice && routes.len() == 1 {
            writeln!(out, "-> scene_{}", routes[0].target.unwrap()).unwrap();
            continue;
        }
        for (j, r) in routes.iter().enumerate() {
            out.push_str("+ ");
            if !r.rules.conditions.is_empty() {
                let expr = r
                    .rules
                    .conditions
                    .iter()
                    .map(operation)
                    .collect::<Vec<_>>()
                    .join(" && ");
                write!(out, "{{{expr}}} ").unwrap();
            }
            let label = if r.label.trim().is_empty() {
                format!("Option {}", j + 1)
            } else {
                r.label.replace(['\n', '\r'], " ")
            };
            writeln!(out, "[{}]", literal(&label)).unwrap();
            for op in &r.rules.effects {
                writeln!(out, "    ~ {}", operation(op)).unwrap();
            }
            writeln!(out, "    -> scene_{}", r.target.unwrap()).unwrap();
        }
        // Invisible sticky fallback prevents a runtime error when every choice is hidden.
        if routes.iter().all(|r| !r.rules.conditions.is_empty()) {
            out.push_str("+ -> END\n");
        }
    }
    Ok(out)
}

pub fn twee(nodes: &[DialogNode]) -> Result<String, String> {
    let (story, start) = prepare(nodes)?;
    let mut out = String::new();
    let title = |i: usize| {
        if i == start {
            "Start".to_owned()
        } else {
            format!(
                "{} · {}",
                i,
                nodes[i]
                    .title
                    .replace(['[', ']', '{', '}', '\r', '\n', '|', '<', '>'], " ")
            )
        }
    };
    for (i, n) in nodes.iter().enumerate() {
        writeln!(out, ":: {}", title(i)).unwrap();
        let text = narration(n);
        if text.lines().any(|line| {
            line.trim_start().starts_with("::")
                || ["[[", "]]", "<<", ">>", "$("]
                    .iter()
                    .any(|s| line.contains(s))
                || (line.trim_start().starts_with('(') && line.contains(':'))
        }) {
            return Err(format!(
                "“{}” contains unsupported Twee markup. Export JSON to keep it intact.",
                n.title
            ));
        }
        writeln!(out, "{text}").unwrap();
        for r in &story.routes[i] {
            let label = r.label.replace(['[', ']', '|', '<', '>', '\r', '\n'], " ");
            writeln!(
                out,
                "[[{}->{}]]",
                if label.trim().is_empty() {
                    "Continue"
                } else {
                    &label
                },
                title(r.target.unwrap())
            )
            .unwrap();
        }
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Value, Variables};

    // Independent reader for the generated knot/choice subset. Parse the Ink
    // itself, without relying on comments or embedded editor data.
    fn read_subset(source: &str) -> Vec<DialogNode> {
        let mut vars = Variables::new();
        let mut scenes = Vec::<DialogNode>::new();
        let mut start = None;
        let unescape = |s: &str| {
            let mut chars = s.chars();
            let mut text = String::new();
            while let Some(c) = chars.next() {
                text.push(if c == '\\' { chars.next().unwrap() } else { c });
            }
            text
        };
        for line in source.lines().map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(assign) = line.strip_prefix("VAR v_") {
                let (name, value) = assign.split_once(" = ").unwrap();
                vars.insert(name.into(), rules::variable(name, value).unwrap());
            } else if let Some(id) = line.strip_prefix("=== ") {
                let mut n = DialogNode::new(NodeKind::Dialog, Point::default());
                n.id = id.strip_suffix(" ===").unwrap().to_string();
                if start.as_ref() == Some(&n.id) {
                    n.kind = NodeKind::Start;
                }
                scenes.push(n);
            } else if scenes.is_empty() {
                start = Some(line.strip_prefix("-> ").unwrap().to_owned());
            } else {
                let n = scenes.last_mut().unwrap();
                if line == "+ -> END" {
                    continue;
                }
                if let Some(option) = line.strip_prefix("+ ") {
                    n.kind = NodeKind::Choice;
                    let (condition, body) = if let Some(rest) = option.strip_prefix('{') {
                        rest.split_once("} ").unwrap()
                    } else {
                        ("", option)
                    };
                    let mut choice = ChoiceOption::new(unescape(
                        body.strip_prefix('[').unwrap().strip_suffix(']').unwrap(),
                    ));
                    choice.condition = condition
                        .split(" && ")
                        .map(|v| v.strip_prefix("v_").unwrap_or(v))
                        .collect::<Vec<_>>()
                        .join(", ");
                    n.choices.push(choice);
                } else if let Some(effect) = line.strip_prefix("~ v_") {
                    let effects = &mut n.choices.last_mut().unwrap().effect;
                    if !effects.is_empty() {
                        effects.push_str(", ");
                    }
                    effects.push_str(effect);
                } else if let Some(dest) = line.strip_prefix("-> ") {
                    if dest == "END" {
                        n.kind = NodeKind::End;
                    } else if let Some(c) = n.choices.last_mut() {
                        c.target = Some(dest.into());
                    } else {
                        n.outputs.push(dest.into());
                    }
                } else {
                    if !n.text.is_empty() {
                        n.text.push('\n');
                    }
                    n.text.push_str(&unescape(line));
                }
            }
        }
        scenes[0].variables = vars;
        scenes
    }

    #[test]
    fn directive_lines_are_escaped_even_after_indentation() {
        let mut g = sample_dialog();
        g[0].speaker = None;
        g[0].text = "INCLUDE hidden.ink\n  VAR a = 12\nTODO: keep".into();
        let out = ink(&g).unwrap();
        for directive in ["INCLUDE", "VAR a", "TODO:"] {
            assert!(
                !out.lines()
                    .any(|line| line.trim_start().starts_with(directive))
            );
            assert!(out.contains(&format!("\\{directive}")));
        }
    }

    #[test]
    fn ink_round_trip_preserves_story_semantics() {
        for index in 0..3 {
            let mut g = crate::library::book(index);
            g.0[0].text = "The [last] door -> #3\n~ {knock} * +".into();
            g.0[1].choices[0].label = "Take [one]".into();
            let loaded = read_subset(&ink(&g.0).unwrap());
            let expected = Story::new(&g.0);
            let actual = Story::new(&loaded);
            assert_eq!(actual.initial, expected.initial);
            assert_eq!(actual.start, expected.start);
            assert_eq!(
                serde_json::to_value(actual.routes).unwrap(),
                serde_json::to_value(expected.routes).unwrap()
            );
            assert_eq!(loaded.len(), g.0.len());
            for (a, b) in g.0.iter().zip(&loaded) {
                assert_eq!(narration(a), b.text);
                assert_eq!(a.kind, b.kind);
            }
        }
    }

    #[test]
    fn refuse_unresolved_routes_and_never_embed_source_as_code() {
        let mut g = crate::library::book(1);
        g.0[1].choices[0].target = None;
        assert!(ink(&g.0).is_err());
        let mut g = sample_dialog();
        g[0].variables
            .insert("bad\n-> END".into(), Value::Flag(false));
        assert!(ink(&g).is_err());
        assert!(ink(&[]).is_err());
    }

    #[test]
    fn twee_uses_resolved_titles() {
        let g = sample_dialog();
        let parsed = crate::twee::parse(&twee(&g).unwrap());
        assert!(parsed.notes.is_empty());
        assert_eq!(parsed.graph.0.len(), g.len() + 1);
        assert!(Story::new(&parsed.graph.0).warnings.is_empty());
    }
}
