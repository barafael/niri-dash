//! Reading and editing config.kdl's document: values of the right type, and changes that keep
//! what was written around them (comments, spacing, the order of things).

use super::SyntaxError;
use kdl::{KdlDocument, KdlEntry, KdlEntryFormat, KdlNode, KdlNodeFormat, KdlValue};

/// A KDL value as a number: a float, or an integer, which is one too (`radius=8` is 8.0).
pub fn float(v: &KdlValue) -> Option<f64> {
    match v {
        KdlValue::Float(f) => Some(*f),
        KdlValue::Integer(i) => Some(*i as f64),
        _ => None,
    }
}

/// A KDL integer that fits an `i32`. A float is not one, not even `2.0`.
pub fn whole(v: &KdlValue) -> Option<i32> {
    match v {
        KdlValue::Integer(i) => i32::try_from(*i).ok(),
        _ => None,
    }
}

/// A property as a whole number: `Ok(None)` if it is missing, and what is wrong with it if it is
/// there but not a whole number (or too large for one).
pub fn int(node: &KdlNode, key: &str) -> Result<Option<i32>, String> {
    node.get(key)
        .map(|v| whole(v).ok_or_else(|| format!("{key}={v} is not a whole number")))
        .transpose()
}

pub fn remove_prop(node: &mut KdlNode, key: &str) {
    node.entries_mut()
        .retain(|e| e.name().is_none_or(|n| n.value() != key));
}

/// Set a property, keeping the entry's position and spacing if it exists.
pub fn set_prop(node: &mut KdlNode, key: &str, value: KdlValue) {
    match node.entry_mut(key) {
        Some(e) => set_entry_value(e, value),
        None => node.push(new_entry(Some(key), value)),
    }
}

/// Change an entry's value. kdl keeps the original text of a value, so that is updated too;
/// an unchanged value keeps its text as written.
pub fn set_entry_value(e: &mut KdlEntry, value: KdlValue) {
    if *e.value() == value {
        return;
    }
    let repr = value_repr(&value);
    e.set_value(value);
    match e.format_mut() {
        Some(f) => f.value_repr = repr,
        None => e.autoformat(),
    }
}

/// A new entry after a space: a property `key=value`, or an argument without a key.
pub fn new_entry(key: Option<&str>, value: KdlValue) -> KdlEntry {
    let repr = value_repr(&value);
    let mut e = match key {
        Some(key) => KdlEntry::new_prop(key, value),
        None => KdlEntry::new(value),
    };
    e.set_format(KdlEntryFormat {
        value_repr: repr,
        leading: " ".into(),
        ..Default::default()
    });
    e
}

pub fn value_repr(v: &KdlValue) -> String {
    match v {
        KdlValue::String(s) => format!("{s:?}"),
        KdlValue::Integer(i) => i.to_string(),
        KdlValue::Float(f) => {
            let s = format!("{f}");
            if s.contains('.') { s } else { format!("{s}.0") }
        }
        KdlValue::Bool(b) => {
            if *b {
                "#true".into()
            } else {
                "#false".into()
            }
        }
        KdlValue::Null => "#null".into(),
    }
}

pub fn set_int(node: &mut KdlNode, key: &str, value: i32) {
    set_prop(node, key, KdlValue::Integer(value.into()));
}

/// Parse a KDL file; a syntax error names its line.
pub fn parse_doc(text: &str) -> Result<KdlDocument, SyntaxError> {
    KdlDocument::parse(text).map_err(|e| match e.diagnostics.first() {
        Some(d) => SyntaxError {
            line: Some(
                text[..d.span.offset().min(text.len())]
                    .lines()
                    .count()
                    .max(1),
            ),
            message: d
                .message
                .clone()
                .or(d.label.clone())
                .unwrap_or_else(|| "syntax error".into()),
        },
        None => SyntaxError {
            line: None,
            message: e.to_string(),
        },
    })
}

/// The newest format of config.kdl this niri-dash reads, and the one it writes.
pub const CONFIG_VERSION: u32 = 1;

/// config.kdl's format: its `version` node, or 1 without one (the release candidates wrote
/// none). One that isn't a whole number from 1 up is an error, and counts as 1.
pub fn version_of(doc: &KdlDocument) -> Result<u32, String> {
    match doc.get_arg("version") {
        None => Ok(1),
        Some(v) => v
            .as_integer()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n >= 1)
            .ok_or_else(|| "version must be a whole number from 1 up, like `version 1`".into()),
    }
}

/// What the `theme colorscheme="…" style="…" { var value … }` node picks; defaults for what it
/// leaves out.
pub struct ThemeLine {
    pub colorscheme: String,
    pub style: String,
    pub overrides: Vec<(String, KdlValue)>,
}

pub fn theme_of(doc: &KdlDocument, warnings: &mut Vec<String>) -> ThemeLine {
    let node = doc.get("theme");
    let name = |key: &str| {
        node.and_then(|n| n.get(key))
            .and_then(KdlValue::as_string)
            .filter(|s| !s.is_empty())
            .unwrap_or("default")
            .to_string()
    };
    let (overrides, bad) = node.map(child_values).unwrap_or_default();
    warnings.extend(
        bad.into_iter()
            .map(|k| format!("theme {{ {k} }}: expected a value")),
    );
    ThemeLine {
        colorscheme: name("colorscheme"),
        style: name("style"),
        overrides,
    }
}

/// The document's theme node, added at the top if there is none.
pub fn theme_node(doc: &mut KdlDocument) -> &mut KdlNode {
    if doc.get("theme").is_none() {
        let mut n = KdlNode::new("theme");
        n.autoformat();
        doc.nodes_mut().insert(0, n);
    }
    doc.get_mut("theme").expect("just ensured")
}

/// How many columns and rows an explicit grid may have.
pub const COLUMNS: std::ops::RangeInclusive<i32> = 4..=48;
pub const ROWS: std::ops::RangeInclusive<i32> = 3..=32;

/// What the `grid columns=C rows=R` node sets, clamped to [`COLUMNS`] and [`ROWS`]; `None`
/// (the screen decides) without one.
pub fn grid_of(doc: &KdlDocument, warnings: &mut Vec<String>) -> Option<(i32, i32)> {
    let node = doc.get("grid")?;
    let whole = |key| int(node, key).ok().flatten();
    let (Some(c), Some(r)) = (whole("columns"), whole("rows")) else {
        warnings.push("grid needs columns= and rows= (whole numbers)".into());
        return None;
    };
    let mut clamp = |v: i32, range: std::ops::RangeInclusive<i32>, what: &str| {
        if !range.contains(&v) {
            warnings.push(format!(
                "grid {what} must be {} to {}",
                range.start(),
                range.end()
            ));
        }
        v.clamp(*range.start(), *range.end())
    };
    Some((clamp(c, COLUMNS, "columns"), clamp(r, ROWS, "rows")))
}

/// Write the grid into the document: update the `grid` node, add one (in place of an old
/// `cell-size` line, or after the theme), or remove it for the automatic grid. A removed node's
/// comments stay, on the node after it.
pub fn write_grid(doc: &mut KdlDocument, grid: Option<(i32, i32)>) {
    let nodes = doc.nodes_mut();
    let at = nodes.iter().position(|n| n.name().value() == "grid");
    match (grid, at) {
        (Some((c, r)), Some(i)) => {
            set_int(&mut nodes[i], "columns", c);
            set_int(&mut nodes[i], "rows", r);
        }
        (Some((c, r)), None) => {
            let mut node = KdlNode::new("grid");
            node.push(new_entry(Some("columns"), KdlValue::Integer(c.into())));
            node.push(new_entry(Some("rows"), KdlValue::Integer(r.into())));
            let mut format = KdlNodeFormat {
                terminator: "\n".into(),
                ..Default::default()
            };
            if let Some(i) = nodes.iter().position(|n| n.name().value() == "cell-size") {
                format.leading = nodes[i]
                    .format()
                    .map(|f| f.leading.clone())
                    .unwrap_or_default();
                node.set_format(format);
                nodes[i] = node;
            } else {
                let i = nodes
                    .iter()
                    .position(|n| n.name().value() == "theme")
                    .map_or(0, |i| i + 1);
                // After a blank line, unless it opens the file.
                format.leading = if i == 0 { String::new() } else { "\n".into() };
                node.set_format(format);
                nodes.insert(i, node);
            }
        }
        (None, Some(i)) => {
            let gone = nodes.remove(i);
            let leading = gone.format().map(|f| f.leading.clone()).unwrap_or_default();
            if !leading.trim().is_empty()
                && let Some(next) = nodes.get_mut(i)
            {
                let mut f = next.format().cloned().unwrap_or_default();
                f.leading = leading + &f.leading;
                next.set_format(f);
            }
        }
        (None, None) => {}
    }
}

/// `name value` children of a node, plus the names of children without a single value.
pub fn child_values(node: &KdlNode) -> (Vec<(String, KdlValue)>, Vec<String>) {
    let mut values = Vec::new();
    let mut bad = Vec::new();
    for child in node.children().map(|c| c.nodes()).unwrap_or_default() {
        let name = child.name().value().to_string();
        match child.entries() {
            [e] if e.name().is_none() => values.push((name, e.value().clone())),
            _ => bad.push(name),
        }
    }
    (values, bad)
}

/// A node's line break may have been stored with a neighbour that is now gone (removed, or all
/// replaced as by a layout reset): make sure every node still starts on its own line.
/// `newline_before`: the text before the first node already ends a line.
pub fn one_per_line(nodes: &mut [KdlNode], mut newline_before: bool, indent: &str) {
    for n in nodes {
        let mut f = n.format().cloned().unwrap_or_default();
        if !newline_before && !f.leading.contains('\n') {
            f.leading = format!("\n{}", f.leading.trim_start_matches([' ', '\t']));
            f.leading.push_str(indent);
            n.set_format(f.clone());
        }
        newline_before = f.terminator.contains('\n');
    }
}

/// Make the node's children exactly `items` (`name value` each), keeping the formatting and
/// comments of children that stay. No items: no children block at all.
pub fn write_children(node: &mut KdlNode, items: &[(String, KdlValue)]) {
    if items.is_empty() {
        node.clear_children();
        if let Some(f) = node.format_mut() {
            f.before_children = String::new();
        }
        return;
    }
    // Children are indented one level deeper than the node.
    let indent = node
        .format()
        .map(|f| f.leading.rsplit('\n').next().unwrap_or("").to_string())
        .unwrap_or_default()
        + "    ";
    let fresh_block = node.children().is_none();
    let children = node.ensure_children();
    let old: Vec<KdlNode> = children.nodes().to_vec();
    let mut nodes = Vec::new();
    for (key, value) in items {
        match old.iter().find(|n| n.name().value() == key) {
            Some(n) => {
                let mut n = n.clone();
                if let Some(e) = n.entry_mut(0) {
                    set_entry_value(e, value.clone());
                }
                nodes.push(n);
            }
            None => {
                let mut n = KdlNode::new(key.as_str());
                n.push(new_entry(None, value.clone()));
                n.set_format(KdlNodeFormat {
                    leading: indent.clone(),
                    terminator: "\n".into(),
                    ..Default::default()
                });
                nodes.push(n);
            }
        }
    }
    // (A fresh block gets its leading newline below.)
    let newline_before =
        fresh_block || children.format().is_some_and(|f| f.leading.ends_with('\n'));
    one_per_line(&mut nodes, newline_before, &indent);
    *children.nodes_mut() = nodes;
    if fresh_block {
        if let Some(f) = node.format_mut() {
            f.before_children = " ".into();
        }
        let closing = indent[..indent.len() - 4].to_string();
        if let Some(c) = node.children_mut().as_mut() {
            let mut f = c.format().cloned().unwrap_or_default();
            f.leading = "\n".into();
            f.trailing = closing;
            c.set_format(f);
        }
    }
}
