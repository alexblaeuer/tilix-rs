/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Session files. The format is Tilix's, so both programs can open them.

use gtk::Orientation;
use serde_json::{Map, Value, json};

use super::layout::{Node, Split};

const VERSION: &str = "1.0";

/// A terminal as stored in a session file.
#[derive(Debug, Clone, PartialEq)]
pub struct TerminalRecord {
    pub profile: String,
    pub directory: String,
    pub uuid: Option<String>,
    pub size: (i32, i32),
    pub maximized: bool,
    pub title: Option<String>,
    pub badge: Option<String>,
    pub command: Option<String>,
    pub read_only: bool,
    /// Whether the terminal takes part when the session synchronizes input.
    pub synchronized_input: bool,
    /// Keys we do not use, kept so that saving does not lose them.
    pub extra: Map<String, Value>,
}

impl Default for TerminalRecord {
    fn default() -> Self {
        Self {
            profile: String::new(),
            directory: String::new(),
            uuid: None,
            size: (0, 0),
            maximized: false,
            title: None,
            badge: None,
            command: None,
            read_only: false,
            synchronized_input: true,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionRecord {
    pub name: String,
    pub uuid: Option<String>,
    pub synchronized_input: bool,
    pub size: Option<(i32, i32)>,
    pub root: Node<TerminalRecord>,
    pub extra: Map<String, Value>,
}

type Object = Map<String, Value>;

fn required<T>(value: Option<T>, key: &str) -> Result<T, String> {
    value.ok_or_else(|| format!("'{key}' is missing or has the wrong type"))
}

fn take_string(object: &mut Object, key: &str) -> Option<String> {
    match object.remove(key) {
        Some(Value::String(text)) => Some(text),
        _ => None,
    }
}

fn take_filled_string(object: &mut Object, key: &str) -> Option<String> {
    take_string(object, key).filter(|text| !text.is_empty())
}

fn take_int(object: &mut Object, key: &str) -> Option<i32> {
    object.remove(key)?.as_i64()?.try_into().ok()
}

fn take_true(object: &mut Object, key: &str) -> bool {
    object.remove(key) == Some(Value::Bool(true))
}

fn take_object(object: &mut Object, key: &str) -> Result<Object, String> {
    match object.remove(key) {
        Some(Value::Object(child)) => Ok(child),
        _ => Err(format!("'{key}' is missing or has the wrong type")),
    }
}

impl SessionRecord {
    /// Reads a session file. `available` is the size to assume if the file has none.
    pub fn parse(text: &str, available: (i32, i32)) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let Value::Object(mut root) = value else {
            return Err("the file does not contain a session".to_owned());
        };
        let width = take_int(&mut root, "width").filter(|w| *w > 0);
        let height = take_int(&mut root, "height").filter(|h| *h > 0);
        let size = width.zip(height);
        let (width, height) = size.unwrap_or(available);
        let whole = (f64::from(width.max(1)), f64::from(height.max(1)));
        let child = take_object(&mut root, "child")?;
        let record = Self {
            name: required(take_string(&mut root, "name"), "name")?,
            uuid: take_filled_string(&mut root, "uuid"),
            synchronized_input: take_true(&mut root, "synchronizedInput"),
            size,
            root: parse_node(child, whole, whole)?,
            extra: {
                // Always written anew.
                root.remove("version");
                root.remove("type");
                root
            },
        };
        Ok(record)
    }

    pub fn to_json(&self) -> String {
        let (width, height) = self.size.unwrap_or((1, 1));
        let whole = (f64::from(width.max(1)), f64::from(height.max(1)));
        let mut root = self.extra.clone();
        root.insert("version".into(), json!(VERSION));
        root.insert("type".into(), json!("Session"));
        root.insert("name".into(), json!(self.name));
        root.insert("synchronizedInput".into(), json!(self.synchronized_input));
        root.insert("width".into(), json!(width));
        root.insert("height".into(), json!(height));
        if let Some(uuid) = &self.uuid {
            root.insert("uuid".into(), json!(uuid));
        }
        root.insert("child".into(), node_to_json(&self.root, whole, whole));
        format!("{:#}\n", Value::Object(root))
    }
}

/// `whole` is the size of the session, `own` the size of this node.
fn parse_node(
    mut node: Object,
    whole: (f64, f64),
    own: (f64, f64),
) -> Result<Node<TerminalRecord>, String> {
    // Like Tilix: everything that is not a terminal is a split.
    let kind = required(take_string(&mut node, "type"), "type")?;
    if kind == "Terminal" {
        return parse_terminal(node).map(Node::Leaf);
    }
    let orientation = match required(take_int(&mut node, "orientation"), "orientation")? {
        0 => Orientation::Horizontal,
        1 => Orientation::Vertical,
        other => return Err(format!("unknown orientation {other}")),
    };
    let ratio = match node.remove("ratio").and_then(|r| r.as_f64()) {
        Some(ratio) => ratio,
        // Files from before Tilix 1.4 only have the position.
        None => {
            let position = required(node.remove("position"), "position")?;
            ratio_from_position(&position, orientation, whole, own)?
        }
    };
    let first = take_object(&mut node, "child1")?;
    let second = take_object(&mut node, "child2")?;
    // The leaves are placeholders: Split::new repairs the ratio we need below.
    let ratio = Split::new(orientation, ratio, Node::Leaf(()), Node::Leaf(())).ratio();
    let (first_size, second_size) = child_sizes(own, orientation, ratio);
    Ok(Node::split(
        orientation,
        ratio,
        parse_node(first, whole, first_size)?,
        parse_node(second, whole, second_size)?,
    ))
}

fn along(size: (f64, f64), orientation: Orientation) -> f64 {
    match orientation {
        Orientation::Horizontal => size.0,
        _ => size.1,
    }
}

fn child_sizes(own: (f64, f64), orientation: Orientation, ratio: f64) -> ((f64, f64), (f64, f64)) {
    match orientation {
        Orientation::Horizontal => ((own.0 * ratio, own.1), (own.0 * (1.0 - ratio), own.1)),
        _ => ((own.0, own.1 * ratio), (own.0, own.1 * (1.0 - ratio))),
    }
}

/// `position` is relative to the whole session: a percentage if it is an
/// integer, a fraction in very old files.
fn ratio_from_position(
    position: &Value,
    orientation: Orientation,
    whole: (f64, f64),
    own: (f64, f64),
) -> Result<f64, String> {
    let fraction = match position.as_i64() {
        Some(percent) => percent as f64 / 100.0,
        None => required(position.as_f64(), "position")?,
    };
    Ok(fraction * along(whole, orientation) / along(own, orientation))
}

fn parse_terminal(mut node: Object) -> Result<TerminalRecord, String> {
    Ok(TerminalRecord {
        profile: required(take_string(&mut node, "profile"), "profile")?,
        directory: required(take_string(&mut node, "directory"), "directory")?,
        uuid: take_filled_string(&mut node, "uuid"),
        size: (
            take_int(&mut node, "width").unwrap_or(0),
            take_int(&mut node, "height").unwrap_or(0),
        ),
        maximized: take_true(&mut node, "maximized"),
        title: take_filled_string(&mut node, "title"),
        badge: take_filled_string(&mut node, "badge"),
        command: take_filled_string(&mut node, "overrideCommand"),
        read_only: take_true(&mut node, "readOnly"),
        synchronized_input: node
            .remove("synchronizedInput")
            .is_none_or(|v| v == Value::Bool(true)),
        extra: node,
    })
}

fn node_to_json(node: &Node<TerminalRecord>, whole: (f64, f64), own: (f64, f64)) -> Value {
    let split = match node {
        Node::Leaf(terminal) => return terminal_to_json(terminal),
        Node::Split(split) => split,
    };
    let (orientation, ratio) = (split.orientation, split.ratio());
    let (first, second) = child_sizes(own, orientation, ratio);
    let position = along(first, orientation) / along(whole, orientation) * 100.0;
    json!({
        "type": "Paned",
        "orientation": if orientation == Orientation::Horizontal { 0 } else { 1 },
        "position": position as i32,
        // serde_json always writes a decimal point for f64. Tilix needs it.
        "ratio": ratio,
        "child1": node_to_json(&split.first, whole, first),
        "child2": node_to_json(&split.second, whole, second),
    })
}

fn terminal_to_json(terminal: &TerminalRecord) -> Value {
    let mut node = terminal.extra.clone();
    node.insert("type".into(), json!("Terminal"));
    node.insert("profile".into(), json!(terminal.profile));
    node.insert("directory".into(), json!(terminal.directory));
    node.insert("width".into(), json!(terminal.size.0));
    node.insert("height".into(), json!(terminal.size.1));
    node.insert("readOnly".into(), json!(terminal.read_only));
    node.insert(
        "synchronizedInput".into(),
        json!(terminal.synchronized_input),
    );
    if terminal.maximized {
        node.insert("maximized".into(), json!(true));
    }
    for (key, text) in [
        ("uuid", &terminal.uuid),
        ("title", &terminal.title),
        ("badge", &terminal.badge),
        ("overrideCommand", &terminal.command),
    ] {
        if let Some(text) = text {
            node.insert(key.into(), json!(text));
        }
    }
    Value::Object(node)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = "2b7c4080-0ddd-46c5-8f23-563fd3ba789d";

    fn terminal(directory: &str) -> TerminalRecord {
        TerminalRecord {
            profile: PROFILE.into(),
            directory: directory.into(),
            ..TerminalRecord::default()
        }
    }

    fn record(root: Node<TerminalRecord>) -> SessionRecord {
        SessionRecord {
            name: "Work ${id}".into(),
            uuid: Some("u".into()),
            synchronized_input: true,
            size: Some((1000, 600)),
            root,
            extra: Map::new(),
        }
    }

    fn ratio(node: &mut Node<TerminalRecord>, path: &[bool]) -> f64 {
        node.split_at(path).unwrap().ratio()
    }

    #[test]
    fn round_trip() {
        let mut second = terminal("/b");
        second.maximized = true;
        second.title = Some("t".into());
        second.command = Some("htop".into());
        second.read_only = true;
        second.badge = Some("B".into());
        second.extra.insert("later".into(), json!(1));
        let inner = Node::split(
            Orientation::Vertical,
            0.3,
            Node::Leaf(second),
            Node::Leaf(terminal("/c")),
        );
        let mut original = record(Node::split(
            Orientation::Horizontal,
            0.25,
            Node::Leaf(terminal("/a")),
            inner,
        ));
        original.extra.insert("future".into(), json!([1, 2]));
        let parsed = SessionRecord::parse(&original.to_json(), (1, 1)).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn position_is_a_percentage_of_the_whole_session() {
        // The inner split is 750 wide; its first child of 375 is 37% of 1000.
        let inner = Node::split(
            Orientation::Horizontal,
            0.5,
            Node::Leaf(terminal("/b")),
            Node::Leaf(terminal("/c")),
        );
        let json = record(Node::split(
            Orientation::Horizontal,
            0.25,
            Node::Leaf(terminal("/a")),
            inner,
        ))
        .to_json();
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["child"]["position"], json!(25));
        assert_eq!(value["child"]["child2"]["position"], json!(37));
        assert!(json.contains("\"ratio\": 0.5"));
    }

    #[test]
    fn files_without_ratio() {
        let file = |outer: &str, inner: &str| {
            format!(
                r#"{{"name":"n","width":1000,"height":600,"child":{{"type":"Paned",
                "orientation":0,"position":{outer},
                "child1":{{"type":"Terminal","profile":"p","directory":""}},
                "child2":{{"type":"Paned","orientation":0,"position":{inner},
                "child1":{{"type":"Terminal","profile":"p","directory":""}},
                "child2":{{"type":"Terminal","profile":"p","directory":""}}}}}}}}"#
            )
        };
        for (outer, inner) in [("20", "40"), ("0.2", "0.4")] {
            let mut root = SessionRecord::parse(&file(outer, inner), (1, 1))
                .unwrap()
                .root;
            assert_eq!(ratio(&mut root, &[]), 0.2);
            assert_eq!(ratio(&mut root, &[true]), 0.5);
        }
    }

    #[test]
    fn whole_number_ratio_is_accepted() {
        let file = r#"{"name":"n","child":{"type":"Paned","orientation":1,"position":50,"ratio":1,
            "child1":{"type":"Terminal","profile":"p","directory":""},
            "child2":{"type":"Terminal","profile":"p","directory":""}}}"#;
        let mut root = SessionRecord::parse(file, (100, 100)).unwrap().root;
        assert_eq!(ratio(&mut root, &[]), 0.99);
    }

    #[test]
    fn errors_name_the_problem() {
        let error = |text| SessionRecord::parse(text, (1, 1)).unwrap_err();
        assert!(error("{").contains("EOF"));
        assert!(error("[]").contains("session"));
        assert!(error(r#"{"name":"n"}"#).contains("'child'"));
        assert!(error(r#"{"name":"n","child":{"type":"Terminal"}}"#).contains("'profile'"));
    }
}
