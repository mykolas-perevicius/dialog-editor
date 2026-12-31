use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Speaker {
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<String>,
}
impl Default for Speaker {
    fn default() -> Self {
        Self {
            color: "#9adacb".into(),
            portrait: None,
        }
    }
}
pub type Cast = BTreeMap<String, Speaker>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DialogNode {
    pub id: String,
    pub title: String,
    pub kind: NodeKind,
    pub position: Point,
    #[serde(default)]
    pub speaker: Option<String>,
    pub text: String,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_outputs: Vec<String>,
    #[serde(default, skip_serializing_if = "crate::rules::Variables::is_empty")]
    pub variables: crate::rules::Variables,
    #[serde(default, skip_serializing_if = "Cast::is_empty")]
    pub cast: Cast,
    #[serde(default)]
    pub choices: Vec<ChoiceOption>,
}

impl DialogNode {
    pub fn new(kind: NodeKind, position: Point) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            title: format!("{} {}", kind.label(), rand_suffix()),
            kind,
            position,
            speaker: None,
            text: String::new(),
            outputs: Vec::new(),
            deleted_outputs: vec![],
            variables: Default::default(),
            cast: Default::default(),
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
            deleted_outputs: vec![],
            variables: Default::default(),
            cast: Default::default(),
            choices: if kind == NodeKind::Choice {
                vec![ChoiceOption::new("Option A")]
            } else {
                Vec::new()
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub condition: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub effect: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_target: Option<String>,
}

impl ChoiceOption {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            label: label.into(),
            condition: String::new(),
            effect: String::new(),
            target: None,
            deleted_target: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConnectionSource {
    Output { node_id: String },
    Choice { node_id: String, choice_id: String },
}

impl ConnectionSource {
    pub fn references(&self, node_id: &str) -> bool {
        match self {
            ConnectionSource::Output { node_id: source } => source == node_id,
            ConnectionSource::Choice {
                node_id: source, ..
            } => source == node_id,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum NodeKind {
    Start,
    Dialog,
    Choice,
    End,
}

impl NodeKind {
    pub fn color(&self) -> &'static str {
        match self {
            NodeKind::Start => "#22c55e",
            NodeKind::Dialog => "#3b82f6",
            NodeKind::Choice => "#facc15",
            NodeKind::End => "#ef4444",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            NodeKind::Start => "Start",
            NodeKind::Dialog => "Dialog",
            NodeKind::Choice => "Choice",
            NodeKind::End => "End",
        }
    }

    pub fn class_name(&self) -> &'static str {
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

pub fn sample_dialog() -> Vec<DialogNode> {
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
            condition: String::new(),
            effect: String::new(),
            target: None,
            deleted_target: None,
        },
        ChoiceOption {
            id: Uuid::new_v4().to_string(),
            label: "Tell me about the whispers.".into(),
            condition: String::new(),
            effect: String::new(),
            target: None,
            deleted_target: None,
        },
        ChoiceOption {
            id: Uuid::new_v4().to_string(),
            label: "I only seek supplies.".into(),
            condition: String::new(),
            effect: String::new(),
            target: None,
            deleted_target: None,
        },
    ];

    let mut peace = DialogNode::with_id(
        "Peaceful Reply",
        NodeKind::Dialog,
        Point {
            x: 1250.0,
            y: -60.0,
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
            y: 340.0,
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
