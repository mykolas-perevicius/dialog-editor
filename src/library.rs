use crate::{analysis::arrange, editor::Graph, model::*, rules::Value};

pub const BOOKS: [(&str, &str, &str); 3] = [
    (
        "The Thirteenth Bell",
        "Mystery",
        "A silent bell rings at low tide. Follow the salt.",
    ),
    (
        "A Penny for Tomorrow",
        "Shopkeeper",
        "An old grocer remembers a debt you forgot.",
    ),
    (
        "Platform Nine in June",
        "Farewell",
        "One train, two sisters and a promise you can still take back.",
    ),
];

pub fn book(index: usize) -> Graph {
    use NodeKind::*;
    let mut nodes = Vec::new();
    let mut scene = |kind, title: &str, speaker: &str, text: &str| {
        let mut n = DialogNode::new(kind, Point::default());
        n.title = title.into();
        n.text = text.into();
        n.speaker = (!speaker.is_empty()).then(|| speaker.into());
        n.choices.clear();
        nodes.push(n);
    };
    let (vars, options) = match index {
        0 => {
            scene(
                Start,
                BOOKS[0].0,
                "",
                "At midnight the drowned chapel rings thirteen times. The bell itself has been in the museum for forty years.",
            );
            scene(
                Choice,
                "The quay",
                "Nell",
                "I count twelve strokes. The last sound is someone knocking back.",
            );
            scene(
                Dialog,
                "Salt on the rope",
                "",
                "A wet rope runs under the pier. Tied to it is a diver’s glove, still warm.",
            );
            scene(
                Dialog,
                "The chart",
                "Nell",
                "See that square? At low tide the old vestry holds a pocket of air.",
            );
            scene(
                End,
                "The fourteenth stroke",
                "",
                "You knock once. Two hands reach up through the trapdoor. The missing diver takes a breath and asks what day it is.",
            );
            scene(
                End,
                "A local legend",
                "",
                "By dawn the tide has filled the chapel. You write down thirteen strokes. Nell crosses out the last one.",
            );
            (
                vec![("rope", Value::Flag(false)), ("chart", Value::Flag(false))],
                vec![
                    (1, "Look under the pier", 2, "rope == false", "rope = true"),
                    (
                        1,
                        "Ask for the tide chart",
                        3,
                        "chart == false",
                        "chart = true",
                    ),
                    (
                        1,
                        "Pull the rope at the vestry door",
                        4,
                        "rope == true, chart == true",
                        "",
                    ),
                    (1, "Wait for daylight", 5, "", ""),
                ],
            )
        }
        1 => {
            scene(
                Start,
                BOOKS[1].0,
                "",
                "Every jar in the shop is labelled with a day of the week. Tomorrow costs two pennies. You have one.",
            );
            scene(
                Choice,
                "The counter",
                "Ivo",
                "What’ll it be? Mind the brown jar. That’s last winter and the lid sticks.",
            );
            scene(
                Dialog,
                "A loan",
                "Ivo",
                "Take tomorrow. Pay me when you get there.",
            );
            scene(
                Choice,
                "The next morning",
                "Ivo",
                "Back already? You always stand on that loose board when you owe me money.",
            );
            scene(
                End,
                "Paid in full",
                "Ivo",
                "Ivo puts your penny in a jar labelled Yesterday. Inside, it lands beside a hundred identical coins.",
            );
            scene(
                End,
                "On the house",
                "Ivo",
                "Keep it. I’ve been lending you that same day for years. This time take a different road home.",
            );
            scene(
                End,
                "Today",
                "",
                "You buy a pear instead. Outside, the afternoon stretches out as far as you can see.",
            );
            (
                vec![("pennies", Value::Number(1.)), ("owes", Value::Flag(false))],
                vec![
                    (1, "Borrow a day", 2, "owes == false", "owes = true"),
                    (1, "Buy a pear", 6, "pennies >= 1", "pennies -= 1"),
                    (
                        3,
                        "Pay the debt",
                        4,
                        "owes == true, pennies >= 1",
                        "pennies -= 1, owes = false",
                    ),
                    (
                        3,
                        "Have we done this before?",
                        5,
                        "owes == true",
                        "owes = false",
                    ),
                ],
            )
        }
        _ => {
            scene(
                Start,
                BOOKS[2].0,
                "",
                "The train is six minutes late. Your sister has already hugged you twice. Neither of you knows what to do with the extra time.",
            );
            scene(
                Choice,
                "At the barrier",
                "June",
                "Did you bring the spare key?",
            );
            scene(
                Choice,
                "The whistle",
                "June",
                "That’s my train. Say something I can remember when I get there.",
            );
            scene(
                End,
                "A room kept ready",
                "",
                "You promise to leave the porch light on. Months later she lets herself in while you’re making toast.",
            );
            scene(
                End,
                "A new address",
                "",
                "You write your new address on her ticket. By September the kitchen wall is tiled with postcards.",
            );
            scene(
                End,
                "The last word",
                "",
                "You say nothing. As the train pulls away, June fogs the glass and draws the crooked house you grew up in.",
            );
            (
                vec![("key", Value::Flag(false))],
                vec![
                    (1, "Slip it into her hand", 2, "", "key = true"),
                    (1, "Tell her the house is sold", 2, "", "key = false"),
                    (2, "Come home whenever you want", 3, "key == true", ""),
                    (2, "Send me a postcard", 4, "key == false", ""),
                    (2, "Hold her hand until the doors close", 5, "", ""),
                ],
            )
        }
    };
    nodes[0].variables = vars
        .into_iter()
        .map(|(name, value)| (name.into(), value))
        .collect();
    for i in 0..nodes.len() {
        if matches!(nodes[i].kind, Start | Dialog) {
            let next = if index == 0 && i > 0 { 1 } else { i + 1 };
            nodes[i].outputs = vec![nodes[next].id.clone()];
        }
    }
    for (i, label, dest, condition, effect) in options {
        let mut c = ChoiceOption::new(label);
        c.target = Some(nodes[dest].id.clone());
        c.condition = condition.into();
        c.effect = effect.into();
        nodes[i].choices.push(c);
    }
    arrange(&mut nodes);
    Graph(nodes)
}

#[test]
fn every_sample_ending_is_playable() {
    for i in 0..3 {
        let g = book(i);
        let report = crate::analysis::report(&g.0);
        assert!(report.hidden.is_empty() && !report.limited);
        assert!(report.endings.len() >= 2 && report.endings.iter().all(|(_, p)| !p.is_empty()));
        assert!(crate::play::Story::new(&g.0).warnings.is_empty());
    }
}
