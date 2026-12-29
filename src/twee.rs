//! A deliberately small, line-oriented Twee reader. See docs/twee.md.
use crate::{editor::Graph, model::*};
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Preview {
    pub graph: Graph,
    pub notes: Vec<String>,
}

fn link(line: &str) -> Option<(&str, &str)> {
    let body = line.strip_prefix("[[")?.strip_suffix("]]")?;
    if body.contains(['[', ']']) {
        return None;
    }
    let (label, target) = body
        .split_once("->")
        .or_else(|| body.split_once('|'))
        .or_else(|| body.split_once("<-").map(|(t, l)| (l, t)))
        .unwrap_or((body, body));
    let (label, target) = (label.trim(), target.trim());
    (!label.is_empty() && !target.is_empty() && !target.contains("://")).then_some((label, target))
}

pub fn parse(source: &str) -> Preview {
    let mut result = Preview::default();
    let notes = &mut result.notes;
    let nodes = &mut result.graph.0;
    let mut ids = HashMap::new();
    let mut links = vec![];
    let mut active = None;
    let mut skipped = false;
    for (index, raw) in source.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = raw.trim();
        let number = index + 1;
        if let Some(header) = line.strip_prefix("::") {
            let title = header.split(['[', '{']).next().unwrap_or("").trim();
            let reason = if title.is_empty() {
                Some("missing title")
            } else if matches!(title, "StoryData" | "StoryTitle" | "StoryInit") {
                Some("special passage")
            } else if header
                .split('{')
                .next()
                .unwrap_or_default()
                .split_once('[')
                .and_then(|(_, s)| s.split_once(']'))
                .is_some_and(|(tags, _)| {
                    tags.split_whitespace()
                        .any(|tag| matches!(tag, "script" | "stylesheet"))
                })
            {
                Some("script or stylesheet")
            } else if ids.contains_key(title) {
                Some("duplicate title")
            } else {
                None
            };
            if let Some(reason) = reason {
                notes.push(format!(
                    "Line {number} · skipped passage {title} ({reason})"
                ));
                active = None;
                skipped = true;
                continue;
            }
            if header.trim() != title {
                notes.push(format!(
                    "Line {number} · skipped tags or metadata on {title}"
                ));
            }
            let i = nodes.len();
            let mut node = DialogNode::new(
                NodeKind::End,
                Point {
                    x: 350. + (i % 3) as f32 * 340.,
                    y: 60. + (i / 3) as f32 * 450.,
                },
            );
            node.title = title.into();
            ids.insert(title, node.id.clone());
            nodes.push(node);
            active = Some(i);
            skipped = false;
        } else if let Some(i) = active {
            let node = &mut nodes[i];
            if let Some((label, target)) = link(line) {
                node.kind = NodeKind::Choice;
                links.push((number, i, label, target));
            } else if ["[[", "]]", "<<", ">>", "$("]
                .iter()
                .any(|s| line.contains(s))
                || (line.starts_with('(') && line.contains(':'))
            {
                notes.push(format!(
                    "Line {number} · skipped unsupported markup or inline link · {line}"
                ));
            } else {
                node.text.push_str(raw);
                node.text.push('\n');
            }
        } else if !skipped && !line.is_empty() {
            notes.push(format!(
                "Line {number} · skipped text outside a passage · {line}"
            ));
        }
    }
    if nodes.is_empty() {
        notes.push("No passages found. Start with :: Start".into());
        return result;
    }
    for node in nodes.iter_mut() {
        node.text = node.text.trim_matches('\n').into();
    }
    for (number, i, label, target) in links {
        let mut choice = ChoiceOption::new(label);
        choice.target = ids.get(target).cloned();
        if choice.target.is_none() {
            notes.push(format!(
                "Line {number} · missing passage {target} · kept unconnected choice"
            ));
        }
        nodes[i].choices.push(choice);
    }
    let mut start = DialogNode::new(NodeKind::Start, Point { x: 40., y: 60. });
    start.title = "Story opening".into();
    start
        .outputs
        .push(ids.get("Start").cloned().unwrap_or_else(|| {
            notes.push(format!("No Start passage · opening at {}", nodes[0].title));
            nodes[0].id.clone()
        }));
    nodes.insert(0, start);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forward_links_cycles_and_ends() {
        let preview = parse(
            ":: Pier\n[[Start]]\n:: Start\nFog.\n[[Go->Pier]]\n[[Leave|Home]]\n[[Home<-Rest]]\n:: Home\nSafe.",
        );
        assert!(preview.notes.is_empty());
        let nodes = preview.graph.0;
        assert_eq!(nodes[0].outputs[0], nodes[2].id);
        assert_eq!(nodes[2].text, "Fog.");
        assert_eq!(nodes[2].choices[0].target.as_ref(), Some(&nodes[1].id));
        assert_eq!(nodes[2].choices[2].label, "Rest");
        assert_eq!(nodes[3].kind, NodeKind::End);
    }
    #[test]
    fn reports_skips_and_never_silently_discards_broken_links() {
        let p = parse(
            ":: StoryData\n{}\n:: Start [tag]\n<<set $x>>\n[[Lost]]\n:: Start\nNo\n:: CSS [stylesheet]\nbody{}",
        );
        for line in [1, 3, 4, 5, 6, 8] {
            assert!(
                p.notes
                    .iter()
                    .any(|n| n.starts_with(&format!("Line {line} ")))
            )
        }
        assert_eq!(p.graph.0.len(), 2);
        assert!(p.graph.0[1].choices[0].target.is_none());
        assert!(parse("No header").graph.0.is_empty());
    }
}

#[test]
fn script_in_a_title_and_less_than_in_dialogue_are_prose() {
    let p = parse(
        ":: A script for two [stage]\n3 < 5\n:: stylesheet notes\nA<B\n:: Code [other script]\nnever\n:: Theme [stylesheet]\nnever",
    );
    assert_eq!(p.graph.0.len(), 3);
    assert_eq!(p.graph.0[1].text, "3 < 5");
    assert_eq!(p.graph.0[2].text, "A<B");
    assert_eq!(
        p.notes
            .iter()
            .filter(|n| n.contains("script or stylesheet"))
            .count(),
        2
    );
}
