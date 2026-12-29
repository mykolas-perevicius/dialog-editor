use crate::{
    model::*,
    rules::{Rules, Variables},
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, serde::Serialize)]
pub struct Route {
    pub rules: Rules,
    pub label: String,
    pub target: Option<usize>,
}

#[derive(serde::Serialize)]
pub struct Story {
    pub initial: Variables,
    pub start: Option<usize>,
    pub routes: Vec<Vec<Route>>,
    pub warnings: Vec<String>,
}

impl Story {
    pub fn new(nodes: &[DialogNode]) -> Self {
        let ids: HashMap<_, _> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();
        let mut starts = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == NodeKind::Start);
        let start = starts.next().map(|(i, _)| i);
        let mut warnings = vec![];
        if start.is_none() {
            warnings.push("No Start node. Add one to play.".into());
        }
        if starts.next().is_some() {
            warnings.push("Multiple Start nodes. Playing from the first.".into());
        }
        let initial = nodes
            .first()
            .map(|n| n.variables.clone())
            .unwrap_or_default();
        let routes: Vec<Vec<Route>> = nodes
            .iter()
            .map(|n| match n.kind {
                NodeKind::End => vec![],
                NodeKind::Choice => n
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let compiled = Rules::compile(&c.condition, &c.effect, &initial);
                        if let Err(error) = &compiled {
                            warnings.push(format!("{} · option {} · {error}", n.title, i + 1));
                        }
                        Route {
                            target: compiled
                                .as_ref()
                                .ok()
                                .and_then(|_| c.target.as_deref())
                                .and_then(|id| ids.get(id).copied()),
                            rules: compiled.unwrap_or_default(),
                            label: if c.label.trim().is_empty() {
                                format!("Option {}", i + 1)
                            } else {
                                c.label.clone()
                            },
                        }
                    })
                    .collect(),
                _ => n
                    .outputs
                    .iter()
                    .map(|id| {
                        let target = ids.get(id.as_str()).copied();
                        let label = if n.outputs.len() == 1 {
                            "Continue".into()
                        } else {
                            target
                                .map(|i| nodes[i].title.clone())
                                .unwrap_or_else(|| "Missing target".into())
                        };
                        Route {
                            label,
                            target,
                            rules: Rules::default(),
                        }
                    })
                    .collect(),
            })
            .collect();

        // Reverse reachability also catches closed loops with no way to finish.
        let mut parents = vec![vec![]; nodes.len()];
        let mut ends = vec![];
        for (i, n) in nodes.iter().enumerate() {
            if n.kind == NodeKind::End {
                ends.push(i);
            }
            for route in &routes[i] {
                if let Some(j) = route.target {
                    parents[j].push(i);
                } else {
                    warnings.push(format!(
                        "Dead end · {} → {} has no valid target",
                        n.title, route.label
                    ));
                }
            }
        }
        let reachable = walk(start.into_iter().collect(), |i| {
            routes[i].iter().filter_map(|r| r.target)
        });
        let can_finish = walk(ends, |i| parents[i].iter().copied());
        for (i, n) in nodes.iter().enumerate() {
            if !reachable.contains(&i) {
                warnings.push(format!("Unreachable · {}", n.title));
            }
            if !can_finish.contains(&i) {
                warnings.push(format!("Dead end · {} has no path to End", n.title));
            }
        }
        Self {
            initial,
            start,
            routes,
            warnings,
        }
    }
}

fn walk<I: Iterator<Item = usize>>(
    mut pending: Vec<usize>,
    next: impl Fn(usize) -> I,
) -> HashSet<usize> {
    let mut visited = HashSet::new();
    while let Some(i) = pending.pop() {
        if visited.insert(i) {
            pending.extend(next(i));
        }
    }
    visited
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_sample_branches_reach_end() {
        let nodes = sample_dialog();
        let story = Story::new(&nodes);
        assert!(story.warnings.is_empty());
        let greeting = story.routes[story.start.unwrap()][0].target.unwrap();
        let choice = story.routes[greeting][0].target.unwrap();
        assert_eq!(story.routes[choice].len(), 3);
        for route in &story.routes[choice] {
            let reply = route.target.unwrap();
            let end = story.routes[reply][0].target.unwrap();
            assert_eq!(nodes[end].kind, NodeKind::End);
            assert!(story.routes[end].is_empty());
        }
    }

    #[test]
    fn broken_choices_and_unreachable_nodes_are_reported() {
        let mut nodes = sample_dialog();
        nodes[2].choices[0].target = None;
        nodes[2].choices[1].target = Some("missing".into());
        let story = Story::new(&nodes);
        assert!(story.routes[2][0].target.is_none());
        assert!(story.routes[2][1].target.is_none());
        assert!(
            story
                .warnings
                .iter()
                .any(|s| s.contains("Unreachable · Peaceful Reply"))
        );
        assert!(
            story
                .warnings
                .iter()
                .any(|s| s.contains("Tell me about the whispers."))
        );
    }

    #[test]
    fn cycles_with_and_without_exits() {
        let mut nodes = sample_dialog();
        let start = nodes[0].id.clone();
        nodes[1].outputs.push(start);
        assert!(Story::new(&nodes).warnings.is_empty());
        nodes[1].outputs.remove(0);
        assert!(
            Story::new(&nodes)
                .warnings
                .iter()
                .any(|s| s.contains("Dead end · Greeting"))
        );
    }

    #[test]
    fn missing_or_multiple_starts_are_explicit() {
        assert!(Story::new(&[]).start.is_none());
        let mut nodes = sample_dialog();
        nodes[1].kind = NodeKind::Start;
        let story = Story::new(&nodes);
        assert_eq!(story.start, Some(0));
        assert!(story.warnings[0].contains("Multiple"));
    }
}
