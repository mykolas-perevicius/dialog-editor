use crate::model::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use uuid::Uuid;

pub const GRID_SIZE: f32 = 50.0;

#[derive(Clone, Debug)]
pub struct DragState {
    pub node_id: String,
    pub pointer_start: Point,
    pub node_start: Point,
    pub preview: Point,
}

impl DragState {
    pub fn translate(&self, nodes: &mut [DialogNode], selection: &[String]) {
        let group = selection.contains(&self.node_id);
        for node in nodes {
            if node.id == self.node_id || (group && selection.contains(&node.id)) {
                node.position.x += self.preview.x - self.node_start.x;
                node.position.y += self.preview.y - self.node_start.y;
            }
        }
    }

    pub fn position(&self, cursor: Point, zoom: f32, snap: bool) -> Point {
        let axis = |start: f32, delta: f32| {
            let value = start + delta / zoom;
            if snap {
                (value / GRID_SIZE).round() * GRID_SIZE
            } else {
                value
            }
        };
        Point {
            x: axis(self.node_start.x, cursor.x - self.pointer_start.x),
            y: axis(self.node_start.y, cursor.y - self.pointer_start.y),
        }
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Graph(pub Vec<DialogNode>);

impl Graph {
    pub fn parse(json: &str) -> Result<Self, String> {
        let mut nodes: Vec<DialogNode> = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut ids = HashSet::new();
        for n in &nodes {
            let mut choices = HashSet::new();
            if !ids.insert(&n.id) || n.choices.iter().any(|c| !choices.insert(&c.id)) {
                return Err("Duplicate node or option ID".into());
            }
            if !n.position.x.is_finite() || !n.position.y.is_finite() {
                return Err("Invalid node position".into());
            }
        }
        // Keep declarations on the first node so legacy exports remain plain arrays.
        let mut cast = Cast::new();
        let mut variables = crate::rules::Variables::new();
        for node in &mut nodes {
            for (name, speaker) in std::mem::take(&mut node.cast) {
                if speaker.color.len() != 7
                    || !speaker.color.starts_with('#')
                    || !speaker.color[1..].chars().all(|v| v.is_ascii_hexdigit())
                    || speaker.portrait.as_ref().is_some_and(|p| {
                        !["data:image/png;base64,", "data:image/jpeg;base64,"]
                            .iter()
                            .any(|prefix| p.starts_with(prefix))
                    })
                {
                    return Err("Invalid speaker colour or portrait".into());
                }
                if cast.insert(name, speaker).is_some() {
                    return Err("Duplicate speaker".into());
                }
            }
            for (name, value) in std::mem::take(&mut node.variables) {
                if variables.insert(name, value).is_some() {
                    return Err("Duplicate variable".into());
                }
            }
        }
        if let Some(first) = nodes.first_mut() {
            first.variables = variables;
            first.cast = cast;
        }
        Ok(Self(nodes))
    }

    pub fn add(&mut self, kind: NodeKind) {
        let count = self.0.len() as f32;
        self.0.push(DialogNode::new(
            kind,
            Point {
                x: 200. + count * 40.,
                y: 120. + count * 30.,
            },
        ));
    }

    pub fn update(&mut self, id: &str, change: impl FnOnce(&mut DialogNode)) {
        if let Some(node) = self.0.iter_mut().find(|n| n.id == id) {
            change(node);
        }
    }

    pub fn add_choice(&mut self, id: &str) {
        self.update(id, |n| {
            if n.kind == NodeKind::Choice {
                n.choices.push(ChoiceOption::new("New option"));
            }
        });
    }

    pub fn remove_choice(&mut self, id: &str, option: &str) {
        self.update(id, |n| n.choices.retain(|c| c.id != option));
    }

    pub fn target(&mut self, id: &str, option: &str, destination: String) {
        self.update(id, |n| {
            if let Some(c) = n.choices.iter_mut().find(|c| c.id == option) {
                c.deleted_target = None;
                c.target = (!destination.is_empty()).then_some(destination);
            }
        });
    }

    pub fn label(&mut self, id: &str, option: &str, text: String) {
        self.update(id, |n| {
            if let Some(c) = n.choices.iter_mut().find(|c| c.id == option) {
                c.label = text;
            }
        });
    }

    pub fn delete(&mut self, ids: &[String]) {
        let vars = self.0.first_mut().map(|n| {
            (
                std::mem::take(&mut n.variables),
                std::mem::take(&mut n.cast),
            )
        });
        let removed: HashMap<_, _> = self
            .0
            .iter()
            .filter(|n| ids.contains(&n.id))
            .map(|n| (n.id.clone(), n.title.clone()))
            .collect();
        self.0.retain(|n| !removed.contains_key(&n.id));
        if let (Some(first), Some(vars)) = (self.0.first_mut(), vars) {
            (first.variables, first.cast) = vars;
        }
        for n in &mut self.0 {
            n.outputs.retain(|id| {
                if let Some(title) = removed.get(id) {
                    n.deleted_outputs.push(title.clone());
                    false
                } else {
                    true
                }
            });
            for c in &mut n.choices {
                if let Some(title) = c.target.as_ref().and_then(|id| removed.get(id)) {
                    c.deleted_target = Some(title.clone());
                    c.target = None;
                }
            }
        }
    }

    pub fn duplicate(&mut self, ids: &[String]) -> Vec<String> {
        let map: HashMap<_, _> = ids
            .iter()
            .map(|id| (id.clone(), Uuid::new_v4().to_string()))
            .collect();
        let mut copies = Vec::new();
        for node in &self.0 {
            let Some(id) = map.get(&node.id) else {
                continue;
            };
            let mut copy = node.clone();
            copy.id = id.clone();
            copy.variables.clear();
            copy.cast.clear();
            copy.title.push_str(" Copy");
            copy.position.x += 80.;
            copy.position.y += 60.;
            for choice in &mut copy.choices {
                choice.id = Uuid::new_v4().to_string();
            }
            for target in copy
                .outputs
                .iter_mut()
                .chain(copy.choices.iter_mut().filter_map(|c| c.target.as_mut()))
            {
                if let Some(new) = map.get(target) {
                    *target = new.clone();
                }
            }
            copies.push(copy);
        }
        let selected = copies.iter().map(|n| n.id.clone()).collect();
        self.0.extend(copies);
        selected
    }

    pub fn connect(&mut self, source: &ConnectionSource, target: &str) {
        if source.references(target) || !self.0.iter().any(|n| n.id == target) {
            return;
        }
        match source {
            ConnectionSource::Output { node_id } => self.update(node_id, |n| {
                if matches!(n.kind, NodeKind::Start | NodeKind::Dialog)
                    && !n.outputs.iter().any(|id| id == target)
                {
                    n.deleted_outputs.pop();
                    n.outputs.push(target.into());
                }
            }),
            ConnectionSource::Choice { node_id, choice_id } => self.update(node_id, |n| {
                if let Some(c) = n.choices.iter_mut().find(|c| c.id == *choice_id) {
                    c.deleted_target = None;
                    c.target = Some(target.into());
                }
            }),
        }
    }
}

const LIMIT: usize = 100;

// History shares unchanged nodes, including their text and options, across edits.
type Snapshot = Vec<Rc<DialogNode>>;

#[derive(Default)]
pub struct History {
    pub current: Graph,
    saved: Snapshot,
    past: VecDeque<Snapshot>,
    future: Vec<Snapshot>,
}

impl History {
    pub fn new(current: Graph) -> Self {
        let saved = current.0.iter().cloned().map(Rc::new).collect();
        Self {
            current,
            saved,
            ..Self::default()
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Graph) -> T) -> (T, bool) {
        let result = change(&mut self.current);
        if self.current.0.iter().eq(self.saved.iter().map(Rc::as_ref)) {
            return (result, false);
        }
        let prior: HashMap<_, _> = self.saved.iter().map(|n| (n.id.as_str(), n)).collect();
        let next = self
            .current
            .0
            .iter()
            .map(|n| match prior.get(n.id.as_str()) {
                Some(old) if old.as_ref() == n => Rc::clone(old),
                _ => Rc::new(n.clone()),
            })
            .collect();
        if self.past.len() == LIMIT {
            self.past.pop_front();
        }
        self.past
            .push_back(std::mem::replace(&mut self.saved, next));
        self.future.clear();
        (result, true)
    }

    pub fn step(&mut self, redo: bool) -> bool {
        if redo {
            let Some(next) = self.future.pop() else {
                return false;
            };
            self.past
                .push_back(std::mem::replace(&mut self.saved, next));
        } else {
            let Some(prev) = self.past.pop_back() else {
                return false;
            };
            self.future.push(std::mem::replace(&mut self.saved, prev));
        }
        self.current.0 = self.saved.iter().map(|n| n.as_ref().clone()).collect();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_uses_world_coordinates_before_snapping() {
        let drag = DragState {
            node_id: "a".into(),
            pointer_start: Point { x: 20., y: 20. },
            node_start: Point { x: 10., y: 0. },
            preview: Point::default(),
        };
        let cursor = Point { x: 90., y: -60. };
        assert_eq!(drag.position(cursor, 2., false), Point { x: 45., y: -40. });
        assert_eq!(drag.position(cursor, 2., true), Point { x: 50., y: -50. });
    }

    #[test]
    fn group_operations_are_atomic_and_remap_internal_links() {
        let mut h = History::new(Graph(sample_dialog()));
        let ids = h.current.0[1..4]
            .iter()
            .map(|n| n.id.clone())
            .collect::<Vec<_>>();
        let original = h.current.clone();
        let drag = DragState {
            node_id: ids[0].clone(),
            node_start: Point::default(),
            pointer_start: Point::default(),
            preview: Point { x: 25., y: 40. },
        };
        round_trip(&mut h, |g| drag.translate(&mut g.0, &ids));
        assert_eq!(h.current.0[0], original.0[0]);
        for i in 1..4 {
            assert_eq!(h.current.0[i].position.x, original.0[i].position.x + 25.);
        }
        round_trip(&mut h, |g| {
            g.duplicate(&ids);
        });
        let list = &h.current.0;
        assert_eq!(list[7].outputs[0], list[8].id);
        assert_eq!(list[8].choices[0].target.as_ref(), Some(&list[9].id));
        assert_eq!(list[8].choices[1].target, list[2].choices[1].target);
        round_trip(&mut h, |g| g.delete(&ids));
        assert!(h.current.0[0].outputs.is_empty());
        assert_eq!(h.current.0.len(), 7);
    }

    #[test]
    fn large_unchanged_text_is_shared_and_old_edits_are_evicted() {
        let mut graph = Graph(sample_dialog());
        graph.0[1].text = "x".repeat(100_000);
        let mut h = History::new(graph);
        for i in 0..3000 {
            h.edit(|g| g.0[0].text = i.to_string());
        }
        assert_eq!(h.past.len(), LIMIT);
        assert!(h.past.iter().all(|snap| Rc::ptr_eq(&snap[1], &h.saved[1])));
    }

    #[test]
    fn optional_fields_preserve_old_arrays_and_survive_copy_and_delete() {
        let legacy = sample_dialog();
        let old = serde_json::to_string(&legacy).unwrap();
        for field in ["variables", "condition", "effect"] {
            assert!(!old.contains(field));
        }
        let mut graph = Graph::parse(&old).unwrap();
        assert_eq!(graph.0, legacy);
        let id = graph.0[0].id.clone();
        graph.0[0]
            .variables
            .insert("key".into(), crate::rules::Value::Flag(true));
        graph.0[2].choices[0].condition = "key == true".into();
        graph.duplicate(std::slice::from_ref(&id));
        assert!(graph.0.last().unwrap().variables.is_empty());
        graph.delete(&[id]);
        assert!(graph.0[0].variables.contains_key("key"));
        assert_eq!(
            Graph::parse(&serde_json::to_string(&graph.0).unwrap()).unwrap(),
            graph
        );
    }

    fn round_trip(h: &mut History, change: impl FnOnce(&mut Graph)) {
        let before = h.current.clone();
        assert!(h.edit(change).1);
        let after = h.current.clone();
        assert!(h.step(false));
        assert_eq!(h.current, before);
        assert!(h.step(true));
        assert_eq!(h.current, after);
    }

    #[test]
    fn every_graph_edit_round_trips() {
        let mut h = History::default();
        round_trip(&mut h, |g| g.add(NodeKind::Choice));
        let id = h.current.0[0].id.clone();
        round_trip(&mut h, |g| g.update(&id, |n| n.title = "A question".into()));
        round_trip(&mut h, |g| {
            g.update(&id, |n| n.speaker = Some("Conductor".into()))
        });
        round_trip(&mut h, |g| g.update(&id, |n| n.text = "Tickets?".into()));
        round_trip(&mut h, |g| g.update(&id, |n| n.position.x = -90.0));
        round_trip(&mut h, |g| g.add_choice(&id));
        let option = h.current.0[0].choices[2].id.clone();
        round_trip(&mut h, |g| g.label(&id, &option, "Here.".into()));
        round_trip(&mut h, |g| {
            g.duplicate(std::slice::from_ref(&id));
        });
        let copy = h.current.0[1].clone();
        assert_ne!(copy.choices[2].id, option);
        let source = ConnectionSource::Choice {
            node_id: id.clone(),
            choice_id: option.clone(),
        };
        round_trip(&mut h, |g| g.connect(&source, &copy.id));
        round_trip(&mut h, |g| g.add(NodeKind::End));
        let end = h.current.0[2].id.clone();
        round_trip(&mut h, |g| g.connect(&source, &end));
        round_trip(&mut h, |g| g.remove_choice(&id, &option));
        round_trip(&mut h, |g| *g = Graph(sample_dialog()));
        round_trip(&mut h, |g| *g = Graph::default());
    }

    #[test]
    fn deletion_restores_all_incoming_links_in_one_step() {
        let mut h = History::new(Graph(sample_dialog()));
        let target = h.current.0[3].id.clone();
        let source = ConnectionSource::Output {
            node_id: h.current.0[0].id.clone(),
        };
        round_trip(&mut h, |g| g.connect(&source, &target));
        assert!(!h.edit(|g| g.connect(&source, &target)).1);
        round_trip(&mut h, |g| g.delete(std::slice::from_ref(&target)));
        assert!(!h.current.0[0].outputs.contains(&target));
        assert!(h.current.0[2].choices[0].target.is_none());
    }

    #[test]
    fn no_ops_keep_redo_but_new_edits_branch_and_history_is_bounded() {
        let mut h = History::default();
        assert!(!h.step(false));
        h.edit(|g| g.add(NodeKind::Start));
        h.step(false);
        h.edit(|g| g.delete(&["missing".into()]));
        assert!(h.can_redo());
        h.edit(|g| g.add(NodeKind::Dialog));
        assert!(!h.can_redo());
        for i in 0..LIMIT {
            h.edit(|g| g.0[0].text = i.to_string());
        }
        for _ in 0..LIMIT {
            assert!(h.step(false));
        }
        assert!(!h.can_undo());
    }

    #[test]
    fn legacy_arrays_load_without_optional_fields() {
        let json =
            r#"[{"id":"a","title":"Hi","kind":"Start","text":"Hello","position":{"x":0,"y":0}}]"#;
        let graph = Graph::parse(json).unwrap();
        assert_eq!(graph.0[0].speaker, None);
        let encoded = serde_json::to_string(&graph.0).unwrap();
        assert_eq!(Graph::parse(&encoded).unwrap(), graph);
        assert!(Graph::parse("{}").is_err());
        assert!(
            Graph::parse(&serde_json::to_string(&vec![&graph.0[0], &graph.0[0]]).unwrap()).is_err()
        );
    }
}
