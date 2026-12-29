//! Structural layout and state-aware story checks. No recursive graph walks.
use crate::{model::*, play::Story, rules::Variables};
use std::collections::{HashSet, VecDeque};

pub fn arrange(nodes: &mut [DialogNode]) {
    let story = Story::new(nodes);
    let mut seen = HashSet::new();
    let mut top = 40.;
    for seed in story.start.into_iter().chain(0..nodes.len()) {
        if !seen.insert(seed) {
            continue;
        }
        let mut pending = VecDeque::from([(seed, 0)]);
        let mut levels = Vec::new();
        while let Some((i, d)) = pending.pop_front() {
            if levels.len() == d {
                levels.push(Vec::new());
            }
            levels[d].push(i);
            for next in story.routes[i].iter().filter_map(|r| r.target) {
                if seen.insert(next) {
                    pending.push_back((next, d + 1));
                }
            }
        }
        let height = |n: &DialogNode| {
            285. + n
                .choices
                .iter()
                .map(|c| 100. + (c.label.chars().count() / 15) as f32 * 18.)
                .sum::<f32>()
        };
        let sizes: Vec<f32> = levels
            .iter()
            .map(|level| level.iter().map(|&i| height(&nodes[i])).sum())
            .collect();
        let tallest = sizes.iter().copied().fold(0., f32::max);
        for (depth, group) in levels.iter().enumerate() {
            let mut y = top + (tallest - sizes[depth]) / 2.;
            for &i in group {
                nodes[i].position = Point {
                    x: 45. + depth as f32 * 345.,
                    y,
                };
                y += height(&nodes[i]);
            }
        }
        top += tallest + 80.;
    }
}

pub fn words(nodes: &[DialogNode]) -> usize {
    nodes
        .iter()
        .map(|n| {
            n.text.split_whitespace().count()
                + n.choices
                    .iter()
                    .map(|c| c.label.split_whitespace().count())
                    .sum::<usize>()
        })
        .sum()
}

pub fn search(nodes: &[DialogNode], input: &str) -> Vec<(String, String)> {
    let query = input.trim().to_lowercase();
    if query.is_empty() {
        return vec![];
    }
    let mut results = vec![];
    for n in nodes {
        for line in [Some(n.title.as_str()), n.speaker.as_deref()]
            .into_iter()
            .flatten()
            .chain(n.text.lines())
            .chain(n.choices.iter().map(|c| c.label.as_str()))
        {
            if line.to_lowercase().contains(&query) {
                results.push((
                    n.id.clone(),
                    if line == n.title {
                        n.title.clone()
                    } else {
                        format!("{} · {line}", n.title)
                    },
                ));
            }
        }
    }
    results
}

#[derive(Default)]
pub struct Report {
    pub endings: Vec<(String, Vec<String>)>,
    pub hidden: Vec<String>,
    pub limited: bool,
    pub cycles: bool,
}

struct Walk {
    node: usize,
    variables: Variables,
    steps: Vec<String>,
    words: usize,
    trail: HashSet<(usize, String)>,
}

pub fn report(nodes: &[DialogNode]) -> Report {
    let story = Story::new(nodes);
    let mut paths = vec![vec![]; nodes.len()];
    let mut seen = HashSet::new();
    let mut result = Report::default();
    let mut pending = Vec::new();
    if let Some(start) = story.start {
        pending.push(Walk {
            node: start,
            variables: story.initial.clone(),
            steps: vec![nodes[start].title.clone()],
            words: 0,
            trail: HashSet::new(),
        });
    }
    let mut budget = 20_000;
    let mut total = 0;
    while let Some(mut state) = pending.pop() {
        let i = state.node;
        let n = &nodes[i];
        if budget == 0 || total >= 500 || state.trail.len() >= 2048 || pending.len() > 2048 {
            result.limited = true;
            break;
        }
        budget -= 1;
        if !state
            .trail
            .insert((i, serde_json::to_string(&state.variables).unwrap()))
        {
            result.cycles = true;
            continue;
        }
        state.words += n.text.split_whitespace().count();
        if n.kind == NodeKind::End {
            paths[i].push(format!(
                "{} · {} words · ~{} s",
                state.steps.join(" → "),
                state.words,
                (state.words * 60).div_ceil(200)
            ));
            total += 1;
            continue;
        }
        let mut routes = story.routes[i]
            .iter()
            .enumerate()
            .rev()
            .filter(|(j, r)| {
                let visible = r.rules.visible(&state.variables);
                if visible {
                    seen.insert((i, *j));
                }
                visible && r.target.is_some()
            })
            .peekable();
        let mut next_states = vec![];
        while let Some((_, r)) = routes.next() {
            let mut variables = state.variables.clone();
            r.rules.apply(&mut variables);
            let mut steps = state.steps.clone();
            let mut count = state.words;
            if n.kind == NodeKind::Choice {
                steps.push(r.label.clone());
                count += r.label.split_whitespace().count();
            } else if story.routes[i].len() > 1 {
                steps.push(r.label.clone());
            }
            let trail = if routes.peek().is_none() {
                std::mem::take(&mut state.trail)
            } else {
                state.trail.clone()
            };
            next_states.push(Walk {
                node: r.target.unwrap(),
                variables,
                words: count,
                steps,
                trail,
            });
        }
        pending.extend(next_states);
    }
    for (i, n) in nodes.iter().enumerate() {
        if n.kind == NodeKind::End {
            result
                .endings
                .push((n.title.clone(), std::mem::take(&mut paths[i])));
        }
        if n.kind == NodeKind::Choice {
            for (j, c) in n.choices.iter().enumerate() {
                if !seen.contains(&(i, j)) {
                    result.hidden.push(format!("{} · {}", n.title, c.label));
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn depth_layout_and_search_include_detached_nodes_and_choice_text() {
        let mut nodes = sample_dialog();
        nodes.push(DialogNode::new(NodeKind::End, Point::default()));
        arrange(&mut nodes);
        assert!(nodes[1].position.x > nodes[0].position.x);
        for (i, n) in nodes.iter().enumerate() {
            assert!(nodes[..i].iter().all(|p| p.position != n.position));
        }
        assert_eq!(search(&nodes, "ONLY SEEK")[0].0, nodes[2].id);
        nodes[0].text = "echo\n".repeat(21);
        assert_eq!(search(&nodes, "echo").len(), 21);
    }
    #[test]
    fn reachability_follows_effects_and_terminates_on_cycles() {
        let mut nodes = sample_dialog();
        nodes[0]
            .variables
            .insert("key".into(), crate::rules::Value::Flag(false));
        let id = nodes[2].id.clone();
        let c = &mut nodes[2].choices;
        c[0].effect = "key = true".into();
        c[0].target = Some(id);
        c[1].condition = "key == true".into();
        c[2].condition = "key == true, key == false".into();
        nodes.push(DialogNode::new(NodeKind::End, Point::default()));
        let r = report(&nodes);
        assert!(r.cycles && !r.limited);
        assert_eq!(r.hidden.len(), 1);
        assert_eq!(r.endings.len(), 2);
        assert!(r.endings[1].1.is_empty());
        assert!(r.endings[0].1[0].contains("peace."));
    }
}
