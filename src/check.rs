//! Build a graph of playable states once, then walk individual paths separately.
//! Merging equivalent states keeps reconverging branches cheap without losing
//! distinct choice sequences when the writer asks for a path report.
use crate::{
    model::*,
    play::Story,
    rules::{self, Rules, Variables},
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;

pub const DEFAULT_STEPS: usize = 20_000;
const MAX_TRANSITIONS: usize = 40_000;
const MAX_STATES: usize = 20_000;

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub struct Finding {
    pub node: usize,
    pub message: String,
}

#[derive(Default)]
struct State {
    node: usize,
    // (original option/output number, destination state)
    exits: Vec<(usize, usize)>,
    complete: bool,
}

#[derive(Default)]
pub struct Audit {
    pub findings: Vec<Finding>,
    pub partial: bool,
    states: Vec<State>,
    hidden: Vec<Finding>,
}
impl Audit {
    fn flag(&mut self, node: usize, message: impl Into<String>) {
        self.findings.push(Finding {
            node,
            message: message.into(),
        });
    }
}

fn validate(nodes: &[DialogNode], story: &Story, a: &mut Audit) -> HashSet<(usize, usize)> {
    let ids: HashSet<_> = nodes.iter().map(|n| &n.id).collect();
    let mut invalid = HashSet::new();
    let mut reads = HashSet::new();
    let mut writes = BTreeMap::new();
    if story.start.is_none() && !nodes.is_empty() {
        a.flag(0, "No Start node. Add one to begin.");
    }
    for (i, n) in nodes.iter().enumerate() {
        if n.kind == NodeKind::Start && story.start != Some(i) {
            a.flag(i, "Extra Start. Only the first starts playback.");
        }
        for title in &n.deleted_outputs {
            a.flag(
                i,
                format!("Deleted link · {title} was removed. Reconnect or dismiss."),
            );
        }
        for target in &n.outputs {
            if !ids.contains(target) {
                a.flag(i, format!("Broken link · missing node {target}"));
            }
        }
        for (j, c) in n.choices.iter().enumerate() {
            let option = format!("Option {} · {}", j + 1, c.label);
            if let Some(title) = &c.deleted_target {
                a.flag(
                    i,
                    format!("Deleted link · {option} used to lead to {title}"),
                );
            }
            match &c.target {
                Some(t) if !ids.contains(t) => a.flag(
                    i,
                    format!("Broken link · {option} points to missing node {t}"),
                ),
                None if c.deleted_target.is_none() => {
                    a.flag(i, format!("Missing destination · {option}"))
                }
                _ => {}
            }
            for (effect, expr) in [(false, &c.condition), (true, &c.effect)] {
                for item in expr.split(',') {
                    let Ok((name, op, _)) = rules::parts(item, effect) else {
                        continue;
                    };
                    if effect {
                        writes.entry(name).or_insert(i);
                    }
                    if !effect || op != "=" {
                        reads.insert(name);
                        if !story.initial.contains_key(name) {
                            a.flag(i, format!("Read before set · {name} in {option}"));
                        }
                    }
                }
            }
            if let Err(error) = Rules::compile(&c.condition, &c.effect, &story.initial) {
                invalid.insert((i, j));
                a.flag(i, format!("Invalid rule · {option} · {error}"));
            }
        }
    }
    for name in story.initial.keys() {
        writes.entry(name).or_insert(0);
    }
    for (name, i) in writes {
        if !reads.contains(name) {
            a.flag(i, format!("Set but never read · {name}"));
        }
    }
    invalid
}

// Iterative Kosaraju. Only a cyclic component with no outgoing edge is a trap.
// A predecessor leading into the trap isn't itself part of the loop.
fn traps(states: &[State]) -> HashSet<usize> {
    let mut reverse = vec![vec![]; states.len()];
    for (i, s) in states.iter().enumerate() {
        for &(_, j) in &s.exits {
            reverse[j].push(i);
        }
    }
    let mut order = vec![];
    let mut seen = vec![false; states.len()];
    for seed in 0..states.len() {
        if seen[seed] {
            continue;
        }
        let mut stack = vec![(seed, false)];
        while let Some((i, exit)) = stack.pop() {
            if exit {
                order.push(i);
                continue;
            }
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            stack.push((i, true));
            for &(_, j) in &states[i].exits {
                if !seen[j] {
                    stack.push((j, false));
                }
            }
        }
    }
    let mut component = vec![usize::MAX; states.len()];
    let mut trapped = HashSet::new();
    for seed in order.into_iter().rev() {
        if component[seed] != usize::MAX {
            continue;
        }
        let mut todo = vec![seed];
        let mut group = vec![];
        while let Some(i) = todo.pop() {
            if component[i] != usize::MAX {
                continue;
            }
            component[i] = seed;
            group.push(i);
            todo.extend(&reverse[i]);
        }
        if group.iter().all(|&i| {
            states[i].complete
                && !states[i].exits.is_empty()
                && states[i].exits.iter().all(|&(_, j)| component[j] == seed)
        }) {
            trapped.extend(group.iter().map(|&i| states[i].node));
        }
    }
    trapped
}

pub fn inspect(nodes: &[DialogNode]) -> Audit {
    let story = Story::new(nodes);
    let mut audit = Audit::default();
    let invalid = validate(nodes, &story, &mut audit);
    let mut reachable = vec![false; nodes.len()];
    let mut visible = HashSet::new();
    let mut dead = HashSet::new();
    let mut ids = HashMap::new();
    let mut pending = VecDeque::new();
    let mut budget = MAX_TRANSITIONS;
    // The rule language only assigns literals, so a variable absent from every
    // condition cannot influence future routes. Keep live Play values untouched.
    let observed: HashSet<_> = story
        .routes
        .iter()
        .flatten()
        .flat_map(|r| r.rules.conditions.iter().map(|c| &c.name))
        .collect();
    let mut relevant = story.initial.clone();
    relevant.retain(|name, _| observed.contains(name));
    // Bound memory as well as visits when a draft has many variables.
    let state_limit = MAX_STATES.min(1_000_000 / relevant.len().max(1));
    let initial = Rc::new(relevant);
    let key = |node, vars: &Variables| {
        // Map keys and value types are stable throughout playback.
        let bits = vars
            .values()
            .map(|v| match v {
                rules::Value::Number(n) => {
                    if *n == 0. {
                        0
                    } else {
                        n.to_bits()
                    }
                }
                rules::Value::Flag(v) => u64::from(*v),
            })
            .collect::<Vec<_>>();
        (node, bits)
    };
    if let Some(node) = story.start {
        ids.insert(key(node, &initial), 0);
        pending.push_back((0, initial));
        audit.states.push(State {
            node,
            ..State::default()
        });
    }
    'walk: while let Some((s, vars)) = pending.pop_front() {
        let i = audit.states[s].node;
        reachable[i] = true;
        for (j, r) in story.routes[i].iter().enumerate() {
            if budget == 0 {
                audit.partial = true;
                break 'walk;
            }
            budget -= 1;
            if invalid.contains(&(i, j)) || !r.rules.visible(&vars) {
                continue;
            }
            visible.insert((i, j));
            let Some(node) = r.target else { continue };
            let mut next = vars.clone();
            if !r.rules.effects.is_empty() {
                r.rules.apply(Rc::make_mut(&mut next));
            }
            let entry = key(node, &next);
            let dest = if let Some(&id) = ids.get(&entry) {
                id
            } else {
                if ids.len() >= state_limit {
                    audit.partial = true;
                    break 'walk;
                }
                let id = audit.states.len();
                ids.insert(entry, id);
                pending.push_back((id, next));
                audit.states.push(State {
                    node,
                    ..State::default()
                });
                id
            };
            audit.states[s].exits.push((j, dest));
        }
        audit.states[s].complete = true;
        if nodes[i].kind != NodeKind::End && audit.states[s].exits.is_empty() {
            dead.insert(i);
        }
    }
    let mut trapped = traps(&audit.states);
    // Also catch disconnected cycles and closed loops whose counters grow forever.
    let structural: Vec<_> = story
        .routes
        .iter()
        .enumerate()
        .map(|(node, rs)| State {
            node,
            complete: true,
            exits: rs
                .iter()
                .enumerate()
                .filter_map(|(j, r)| Some((j, r.target?)))
                .collect(),
        })
        .collect();
    trapped.extend(traps(&structural));
    let mut connected = vec![false; nodes.len()];
    let mut todo = story.start.into_iter().collect::<Vec<_>>();
    while let Some(i) = todo.pop() {
        if std::mem::replace(&mut connected[i], true) {
            continue;
        }
        todo.extend(structural[i].exits.iter().map(|&(_, dest)| dest));
    }
    for (i, n) in nodes.iter().enumerate() {
        if !connected[i] || (!reachable[i] && !audit.partial) {
            audit.flag(i, "Unreachable from Start");
        }
        if n.kind != NodeKind::End
            && (dead.contains(&i) || story.routes[i].iter().all(|r| r.target.is_none()))
        {
            audit.flag(
                i,
                "Dead end · no playable exit in at least one state. Connect a route or use End.",
            );
        }
        if trapped.contains(&i) {
            audit.flag(i, "Loop with no way out · no exit from this cycle");
        }
        if n.kind == NodeKind::Choice && !audit.partial {
            for (j, c) in n.choices.iter().enumerate() {
                if visible.contains(&(i, j)) || invalid.contains(&(i, j)) {
                    continue;
                }
                let reason = if reachable[i] {
                    "Condition never true"
                } else {
                    "Choice on unreachable node"
                };
                let finding = Finding {
                    node: i,
                    message: format!("{reason} · option {} · {}", j + 1, c.label),
                };
                if reachable[i] {
                    audit.findings.push(finding.clone());
                }
                audit.hidden.push(finding);
            }
        }
    }
    audit
}

// Each transition stores one parent index. Sibling routes share their prefix,
// and a long run never recursively drops a chain of linked allocations.
struct Trace {
    parent: Option<usize>,
    source: usize,
    option: usize,
    target: usize,
}
pub struct Path {
    last: Option<usize>,
    words: usize,
}
pub struct Replay {
    pub text: String,
    pub choices: Vec<usize>,
}
#[derive(Default)]
pub struct Report {
    traces: Vec<Trace>,
    pub endings: Vec<(String, Vec<Path>)>,
    pub hidden: Vec<Finding>,
    pub limited: bool,
    pub cycles: bool,
    pub checked: usize,
    pub reached: usize,
    pub steps: usize,
}

impl Report {
    pub fn route(&self, nodes: &[DialogNode], path: &Path) -> Replay {
        let mut trace = path.last;
        let mut labels = vec![];
        let mut choices = vec![];
        while let Some(id) = trace {
            let edge = &self.traces[id];
            let n = &nodes[edge.source];
            let j = edge.option;
            choices.push(j);
            if n.kind == NodeKind::Choice || n.outputs.len() > 1 {
                let label = if n.kind == NodeKind::Choice {
                    &n.choices[j].label
                } else {
                    &nodes[edge.target].title
                };
                labels.push(format!("{} · #{} {label}", n.title, j + 1));
            }
            if edge.parent.is_none() {
                labels.push(n.title.clone());
            }
            trace = edge.parent;
        }
        choices.reverse();
        labels.reverse();
        let words = path.words;
        Replay {
            text: format!(
                "{} · {words} words · ~{} s",
                labels.join(" → "),
                (words * 60).div_ceil(200)
            ),
            choices,
        }
    }
}

struct Frame {
    trace: Option<usize>,
    state: usize,
    next: usize,
    words: usize,
}

impl Audit {
    // One step enters a scene. A repeated state closes just the current branch.
    // The explicit stack keeps 2,000-node chains off the Wasm call stack.
    pub fn play(&self, nodes: &[DialogNode], limit: usize) -> Report {
        let mut out = Report {
            hidden: self.hidden.clone(),
            limited: self.partial,
            ..Report::default()
        };
        let mut endings = HashMap::new();
        for (i, n) in nodes.iter().enumerate() {
            if n.kind == NodeKind::End {
                endings.insert(i, out.endings.len());
                out.endings.push((n.title.clone(), vec![]));
            }
        }
        if self.states.is_empty() {
            return out;
        }
        let counts: Vec<_> = nodes
            .iter()
            .map(|n| n.text.split_whitespace().count())
            .collect();
        let mut active = vec![false; self.states.len()];
        let mut stack = vec![Frame {
            trace: None,
            state: 0,
            next: 0,
            words: 0,
        }];
        while let Some(frame) = stack.last_mut() {
            let s = frame.state;
            let state = &self.states[s];
            let node = state.node;
            if frame.next == 0 {
                if out.steps >= limit {
                    out.limited = true;
                    break;
                }
                out.steps += 1;
                if active[s] {
                    out.cycles = true;
                    out.checked += 1;
                    stack.pop();
                    continue;
                }
                frame.words += counts[node];
                if let Some(&end) = endings.get(&node) {
                    let routes = &mut out.endings[end].1;
                    if routes.is_empty() {
                        out.reached += 1;
                    }
                    routes.push(Path {
                        last: frame.trace,
                        words: frame.words,
                    });
                    out.checked += 1;
                    stack.pop();
                    continue;
                }
                if state.exits.is_empty() {
                    if state.complete {
                        out.checked += 1;
                    }
                    stack.pop();
                    continue;
                }
                active[s] = true;
            }
            if let Some(&(j, target)) = state.exits.get(frame.next) {
                frame.next += 1;
                let words = frame.words
                    + if nodes[node].kind == NodeKind::Choice {
                        nodes[node].choices[j].label.split_whitespace().count()
                    } else {
                        0
                    };
                out.traces.push(Trace {
                    parent: frame.trace,
                    source: node,
                    option: j,
                    target: self.states[target].node,
                });
                stack.push(Frame {
                    trace: Some(out.traces.len() - 1),
                    state: target,
                    next: 0,
                    words,
                });
            } else {
                active[s] = false;
                stack.pop();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{editor::Graph, rules::Value};

    fn has(a: &Audit, i: usize, needle: &str) -> bool {
        a.findings
            .iter()
            .any(|f| f.node == i && f.message.contains(needle))
    }

    #[test]
    fn distinguishes_unreachable_dead_end_deleted_and_broken() {
        let mut g = Graph(sample_dialog());
        let id = g.0[3].id.clone();
        g.delete(&[id]);
        g.0[3].outputs.clear();
        g.0[4].outputs = vec!["gone".into()];
        let a = inspect(&g.0);
        assert!(has(&a, 2, "Deleted link"));
        assert!(has(&a, 3, "Dead end"));
        assert!(has(&a, 4, "Broken link"));
        assert!(has(&a, 5, "Unreachable"));
        assert!(!has(&a, 5, "Dead end"));
    }

    #[test]
    fn detects_missing_reads_compound_updates_and_unused_writes() {
        let mut n = sample_dialog();
        n[0].variables.insert("score".into(), Value::Number(0.));
        n[0].variables.insert("unused".into(), Value::Flag(false));
        let c = &mut n[2].choices;
        c[0].effect = "score = 1".into();
        c[1].condition = "never == true".into();
        c[2].effect = "cost += 1".into();
        let a = inspect(&n);
        assert!(has(&a, 2, "Read before set · never"));
        assert!(has(&a, 2, "Read before set · cost"));
        assert!(has(&a, 2, "Set but never read · score"));
        assert!(has(&a, 0, "Set but never read · unused"));
        assert!(!has(&a, 2, "Condition never true"));
    }

    #[test]
    fn closed_loop_is_not_confused_with_a_revisitable_hub() {
        let mut n = sample_dialog();
        n[0].variables.insert("gate".into(), Value::Flag(false));
        n[3].outputs = vec![n[2].id.clone()];
        assert!(!has(&inspect(&n), 2, "Loop"));
        n[2].choices[1].condition = "gate == true".into();
        n[2].choices[2].condition = "gate == true".into();
        let a = inspect(&n);
        assert!(has(&a, 2, "Loop") && has(&a, 3, "Loop"));
        assert!(!has(&a, 1, "Loop"));
        assert!(has(&a, 2, "Condition never true"));
        n[2].choices[0].effect = "gate = true".into();
        assert!(!has(&inspect(&n), 2, "Loop"));
    }

    #[test]
    fn exact_route_indices_survive_duplicate_labels_and_convergence() {
        let mut n = sample_dialog();
        n[2].choices[0].label = "Go".into();
        n[2].choices[1].label = "Go".into();
        let a = inspect(&n);
        let short = a.play(&n, 5);
        assert_eq!((short.checked, short.reached, short.steps), (1, 1, 5));
        assert!(short.limited);
        let done = a.play(&n, 9);
        assert_eq!((done.checked, done.reached), (3, 1));
        assert!(!done.limited);
        let paths = &done.endings[0].1;
        assert_eq!(done.route(&n, &paths[1]).choices, vec![0, 0, 1, 0]);
        assert_ne!(
            done.route(&n, &paths[0]).text,
            done.route(&n, &paths[1]).text
        );
    }

    #[test]
    fn irrelevant_counter_does_not_hide_a_loop_or_starve_sibling_endings() {
        let mut n = sample_dialog();
        n[0].variables.insert("visits".into(), Value::Number(0.));
        n[2].choices[0].effect = "visits += 1".into();
        n[2].choices[0].target = Some(n[2].id.clone());
        let a = inspect(&n);
        let r = a.play(&n, 100);
        assert!(r.cycles && !r.limited);
        assert_eq!(r.reached, 1);
        assert!(!has(&a, 2, "Loop"));
    }

    #[test]
    fn bounded_exploration_does_not_call_unseen_conditions_impossible() {
        let mut n = sample_dialog();
        n[0].variables.insert("visits".into(), Value::Number(0.));
        n[2].choices[0].effect = "visits += 1".into();
        n[2].choices[0].target = Some(n[2].id.clone());
        n[2].choices[1].condition = "visits >= 30000".into();
        let a = inspect(&n);
        assert!(a.partial);
        assert!(!has(&a, 2, "Condition never true"));
        assert!(!has(&a, 4, "Unreachable"));
        assert!(a.play(&n, 10).limited);
    }

    #[test]
    fn tree_with_a_thousand_endings_is_not_cut_off_at_five_hundred() {
        let mut nodes = vec![];
        for i in 0..2000 {
            let mut node = DialogNode::new(NodeKind::End, Point::default());
            node.id = i.to_string();
            if i == 0 {
                node.kind = NodeKind::Start;
                node.outputs = vec!["1".into()];
            } else if i < 1000 {
                node.kind = NodeKind::Dialog;
                node.outputs = vec![(i * 2).to_string(), (i * 2 + 1).to_string()];
            }
            nodes.push(node);
        }
        let a = inspect(&nodes);
        let r = a.play(&nodes, 2000);
        assert_eq!((r.steps, r.checked, r.reached), (2000, 1000, 1000));
        assert!(!r.limited);
        assert_eq!(r.traces.len(), 1999);
    }

    #[test]
    fn long_chain_uses_no_recursive_walk() {
        let mut n = Vec::new();
        for i in 0..2000 {
            let mut node = DialogNode::new(NodeKind::Dialog, Point::default());
            node.id = i.to_string();
            if i < 1999 {
                node.outputs.push((i + 1).to_string());
            }
            n.push(node);
        }
        n[0].kind = NodeKind::Start;
        n[1999].kind = NodeKind::End;
        let audit = inspect(&n);
        assert!(audit.findings.is_empty());
        assert!(audit.play(&n, 1999).limited);
        let run = audit.play(&n, 2000);
        assert_eq!((run.checked, run.reached, run.steps), (1, 1, 2000));
        assert!(!run.limited);
    }
}
