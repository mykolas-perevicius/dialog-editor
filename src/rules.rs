//! Compile the tiny rule language to data shared with the offline player.
//! Story text is never evaluated as JavaScript.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Flag(bool),
    Number(f64),
}
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Flag(b) => b.fmt(f),
            Self::Number(n) => n.fmt(f),
        }
    }
}
pub type Variables = BTreeMap<String, Value>;

pub fn variable(name: &str, input: &str) -> Result<Value, String> {
    if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("Use a name like coins or has_key".into());
    }
    match input.trim() {
        "true" => Ok(Value::Flag(true)),
        "false" => Ok(Value::Flag(false)),
        s => s
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(Value::Number)
            .ok_or_else(|| "Enter a number, true or false".into()),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Operation {
    pub(crate) name: String,
    pub(crate) op: String,
    pub(crate) value: Value,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Rules {
    pub(crate) conditions: Vec<Operation>,
    pub(crate) effects: Vec<Operation>,
}

pub fn parts(item: &str, effect: bool) -> Result<(&str, &str, &str), String> {
    let ops: &[&str] = if effect {
        &["+=", "-=", "="]
    } else {
        &["==", "!=", ">=", "<=", ">", "<"]
    };
    ops.iter()
        .find_map(|op| item.split_once(op).map(|(n, v)| (n.trim(), *op, v)))
        .ok_or_else(|| format!("Expected {}", ops.join(" or ")))
}

fn parse(text: &str, vars: &Variables, effect: bool) -> Result<Vec<Operation>, String> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    text.split(',')
        .map(|item| {
            let (name, op, literal) = parts(item, effect)?;
            let initial = vars
                .get(name)
                .ok_or_else(|| format!("Define {name} in Variables first"))?;
            let value = variable(name, literal)?;
            match (initial, value) {
                (Value::Flag(_), Value::Flag(_)) if matches!(op, "=" | "==" | "!=") => (),
                (Value::Number(_), Value::Number(_)) => (),
                _ => return Err(format!("Check the type and operator for {name}")),
            }
            Ok(Operation {
                name: name.into(),
                op: op.into(),
                value,
            })
        })
        .collect()
}

impl Rules {
    pub fn compile(condition: &str, effect: &str, vars: &Variables) -> Result<Self, String> {
        Ok(Self {
            conditions: parse(condition, vars, false)?,
            effects: parse(effect, vars, true)?,
        })
    }
    pub fn visible(&self, vars: &Variables) -> bool {
        self.conditions.iter().all(|rule| {
            let Some(&v) = vars.get(&rule.name) else {
                return false;
            };
            match rule.op.as_str() {
                "==" => v == rule.value,
                "!=" => v != rule.value,
                op => {
                    let (Value::Number(x), Value::Number(y)) = (v, rule.value) else {
                        return false;
                    };
                    match op {
                        ">" => x > y,
                        "<" => x < y,
                        ">=" => x >= y,
                        "<=" => x <= y,
                        _ => false,
                    }
                }
            }
        })
    }
    pub fn apply(&self, vars: &mut Variables) {
        for rule in &self.effects {
            let Some(v) = vars.get_mut(&rule.name) else {
                continue;
            };
            if rule.op == "=" {
                *v = rule.value;
            } else if let (Value::Number(x), Value::Number(y)) = (*v, rule.value) {
                let next = if rule.op == "+=" { x + y } else { x - y };
                if next.is_finite() {
                    *v = Value::Number(next);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spending_changes_visibility_without_touching_initial_values() {
        let start = Variables::from([
            ("coins".into(), Value::Number(3.)),
            ("key".into(), Value::Flag(false)),
        ]);
        let buy =
            Rules::compile("coins >= 2, key == false", "coins -= 2, key = true", &start).unwrap();
        let mut live = start.clone();
        assert!(buy.visible(&live));
        buy.apply(&mut live);
        assert!(!buy.visible(&live));
        assert!(
            Rules::compile("coins == 1, key == true", "", &start)
                .unwrap()
                .visible(&live)
        );
        assert!(buy.visible(&start));
    }
    #[test]
    fn rejects_unknown_names_and_mixed_types() {
        let vars = Variables::from([("flag".into(), Value::Flag(false))]);
        for (c, e) in [
            ("missing == 1", ""),
            ("flag >= false", ""),
            ("", "flag += 1"),
            ("", "flag = 1"),
        ] {
            assert!(Rules::compile(c, e, &vars).is_err());
        }
    }
}
