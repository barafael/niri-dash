//! config.kdl as a document that [`Op`]s change, keeping track of which node is which widget.

use super::{
    Op, Rect, Shape, Widget, WidgetId,
    doc::{
        child_values, grid_of, int, one_per_line, remove_prop, set_int, set_prop, theme_node,
        theme_of, write_children, write_grid,
    },
};
use kdl::{KdlDocument, KdlNode, KdlNodeFormat, KdlValue};
use std::collections::HashMap;

/// config.kdl's document, with an id for each node of its `layout` block.
#[derive(Debug, Clone)]
pub struct ConfigFile {
    doc: KdlDocument,

    /// One per node of the `layout` block, in order: widgets, and nodes niri-dash doesn't know
    /// (which no op names).
    ids: Vec<WidgetId>,

    /// The id after the largest one given out.
    next_id: u32,

    /// Widgets that were removed, as they were in the file: an [`Op::Add`] of one brings it back
    /// with its comments.
    removed: HashMap<WidgetId, KdlNode>,

    /// Nodes that were given a line break of their own when the one before them went, with the
    /// spacing they had: a node that comes back before one gives it its spacing back.
    broken: HashMap<WidgetId, String>,
}

/// The nodes of the `layout` block.
fn layout_nodes(doc: &KdlDocument) -> &[KdlNode] {
    doc.get("layout")
        .and_then(KdlNode::children)
        .map_or(&[], KdlDocument::nodes)
}

impl ConfigFile {
    /// The file `doc`, its widgets numbered from 1 in the order they are written.
    pub fn open(doc: KdlDocument) -> Self {
        let n = layout_nodes(&doc).len() as u32;
        Self {
            ids: (1..=n).map(WidgetId).collect(),
            next_id: n + 1,
            doc,
            removed: HashMap::new(),
            broken: HashMap::new(),
        }
    }

    pub fn doc(&self) -> &KdlDocument {
        &self.doc
    }

    /// The id of each node of the `layout` block, in order.
    pub fn ids(&self) -> &[WidgetId] {
        &self.ids
    }

    /// An id no widget has had.
    pub fn next_id(&self) -> u32 {
        self.next_id
    }

    pub fn text(&self) -> String {
        self.doc.to_string()
    }

    /// The file as it is now on disk, edited by someone else: widgets that are still there (the
    /// same kind at the same place, or else the same kind) keep their ids, so whoever shows them
    /// can tell what changed.
    pub fn reload(&mut self, doc: KdlDocument) {
        let key = |n: &KdlNode| {
            let at = |k| int(n, k).ok().flatten();
            (n.name().value().to_string(), at("col"), at("row"))
        };
        let old: Vec<_> = layout_nodes(&self.doc).iter().map(key).collect();
        let mut used = vec![false; old.len()];
        let mut ids = Vec::new();
        for node in layout_nodes(&doc) {
            let (name, col, row) = key(node);
            let same = (0..old.len())
                .find(|&i| !used[i] && old[i] == (name.clone(), col, row))
                .or_else(|| (0..old.len()).find(|&i| !used[i] && old[i].0 == name));
            ids.push(match same {
                Some(i) => {
                    used[i] = true;
                    self.ids[i]
                }
                None => {
                    self.next_id += 1;
                    WidgetId(self.next_id - 1)
                }
            });
        }
        self.ids = ids;
        self.doc = doc;
    }

    /// Make the changes, in order. An op for a widget that isn't there does nothing.
    pub fn apply(&mut self, ops: impl IntoIterator<Item = Op>) {
        let mut nodes: Vec<KdlNode> = layout_nodes(&self.doc).to_vec();
        let mut ids = std::mem::take(&mut self.ids);
        for op in ops {
            let at = |ids: &[WidgetId], id| ids.iter().position(|&i| i == id);
            match op {
                Op::Theme { colorscheme, style } => {
                    let have = theme_of(&self.doc, &mut Vec::new());
                    if (have.colorscheme, have.style) != (colorscheme.clone(), style.clone()) {
                        let node = theme_node(&mut self.doc);
                        set_prop(node, "colorscheme", colorscheme.into());
                        set_prop(node, "style", style.into());
                    }
                }
                Op::StyleOverrides(overrides) => {
                    if theme_of(&self.doc, &mut Vec::new()).overrides != overrides {
                        write_children(theme_node(&mut self.doc), &overrides);
                    }
                }
                Op::Grid(grid) => {
                    if grid_of(&self.doc, &mut Vec::new()) != grid {
                        write_grid(&mut self.doc, grid);
                    }
                }
                Op::Remove(id) => {
                    if let Some(i) = at(&ids, id) {
                        ids.remove(i);
                        self.removed.insert(id, nodes.remove(i));
                    }
                }
                Op::Add { id, before, widget } => {
                    if at(&ids, id).is_some() {
                        continue;
                    }
                    let mut node = self.removed.remove(&id).unwrap_or_else(|| {
                        let mut node = KdlNode::new(widget.name.as_str());
                        node.set_format(KdlNodeFormat {
                            leading: "    ".into(),
                            terminator: "\n".into(),
                            ..Default::default()
                        });
                        node
                    });
                    write_widget(&mut node, &widget);
                    let i = before.and_then(|b| at(&ids, b)).unwrap_or(nodes.len());
                    if let Some(next) = nodes.get_mut(i)
                        && let Some(leading) = self.broken.remove(&ids[i])
                    {
                        set_leading(next, leading);
                    }
                    nodes.insert(i, node);
                    ids.insert(i, id);
                    self.next_id = self.next_id.max(id.0 + 1);
                }
                Op::Place {
                    id,
                    at: rect,
                    shape,
                    default_shape,
                } => {
                    if let Some(i) = at(&ids, id) {
                        place(&mut nodes[i], rect, shape, default_shape);
                    }
                }
                Op::Pin { id, pinned } => {
                    if let Some(i) = at(&ids, id) {
                        pin(&mut nodes[i], pinned);
                    }
                }
                Op::Settings { id, values } => {
                    if let Some(i) = at(&ids, id)
                        && child_values(&nodes[i]).0 != values
                    {
                        write_children(&mut nodes[i], &values);
                    }
                }
            }
        }
        if self.doc.get("layout").is_none() {
            self.doc.nodes_mut().push(KdlNode::new("layout"));
        }
        let layout = self.doc.get_mut("layout").expect("just ensured");
        let fresh_block = layout.children().is_none();
        let children = layout.ensure_children();
        // A node's line break may have gone with a neighbour that was removed.
        let newline_before =
            fresh_block || children.format().is_some_and(|f| f.leading.ends_with('\n'));
        let was: Vec<String> = nodes.iter().map(leading).collect();
        one_per_line(&mut nodes, newline_before, "    ");
        for ((node, was), &id) in nodes.iter().zip(was).zip(&ids) {
            if leading(node) != was {
                self.broken.entry(id).or_insert(was);
            }
        }
        *children.nodes_mut() = nodes;
        if fresh_block {
            layout.autoformat();
        }
        self.ids = ids;
        // Parsed again, so later changes work against exactly the text there is.
        if let Ok(doc) = KdlDocument::parse(&self.doc.to_string()) {
            self.doc = doc;
        }
    }
}

/// What comes before a node: spacing, comments, the line break.
fn leading(node: &KdlNode) -> String {
    node.format().map(|f| f.leading.clone()).unwrap_or_default()
}

fn set_leading(node: &mut KdlNode, leading: String) {
    let mut f = node.format().cloned().unwrap_or_default();
    f.leading = leading;
    node.set_format(f);
}

/// Write all of `widget` into its node: where it is first, as a new node lists it.
fn write_widget(node: &mut KdlNode, widget: &Widget) {
    if child_values(node).0 != widget.settings {
        write_children(node, &widget.settings);
    }
    set_int(node, "col", widget.at.col);
    set_int(node, "row", widget.at.row);
    pin(node, widget.pinned);
    place(node, widget.at, widget.shape, widget.default_shape);
}

fn pin(node: &mut KdlNode, pinned: bool) {
    if pinned {
        set_prop(node, "pinned", KdlValue::Bool(true));
    } else {
        remove_prop(node, "pinned");
    }
}

/// Where the widget is, how big, and its shape: `size` for a round one, `width` and `height` for
/// a rectangle, and `shape` where it isn't the kind's own.
fn place(node: &mut KdlNode, at: Rect, shape: Shape, default_shape: Shape) {
    set_int(node, "col", at.col);
    set_int(node, "row", at.row);
    match shape {
        Shape::Round => {
            remove_prop(node, "width");
            remove_prop(node, "height");
            set_int(node, "size", at.w);
            set_prop(node, "shape", Shape::Round.as_ref().into());
        }
        Shape::Rect => {
            remove_prop(node, "size");
            if default_shape == Shape::Round {
                // Without it, the widget would come back round.
                set_prop(node, "shape", Shape::Rect.as_ref().into());
            } else {
                remove_prop(node, "shape");
            }
            set_int(node, "width", at.w);
            set_int(node, "height", at.h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "// mine\nlayout {\n    // the clock\n    clock col=0 row=0 width=4 height=2\n    mystery 1\n    calendar col=4 row=0 width=4 height=4\n}\n";

    fn open(text: &str) -> ConfigFile {
        ConfigFile::open(KdlDocument::parse(text).unwrap())
    }

    fn widget(name: &str, col: i32) -> Widget {
        Widget {
            name: name.into(),
            at: Rect {
                col,
                row: 4,
                w: 3,
                h: 2,
            },
            shape: Shape::Rect,
            default_shape: Shape::Rect,
            pinned: false,
            settings: Vec::new(),
        }
    }

    #[test]
    fn every_node_of_the_layout_has_an_id() {
        let f = open(TEXT);
        assert_eq!(f.ids(), [WidgetId(1), WidgetId(2), WidgetId(3)]);
        assert_eq!(f.next_id(), 4);
    }

    #[test]
    fn a_removed_widget_comes_back_where_it_was() {
        let mut f = open(TEXT);
        f.apply([Op::Remove(WidgetId(1))]);
        assert!(!f.text().contains("clock"), "{}", f.text());
        f.apply([Op::Add {
            id: WidgetId(1),
            before: Some(WidgetId(2)),
            widget: Widget {
                at: Rect {
                    col: 0,
                    row: 0,
                    w: 4,
                    h: 2,
                },
                ..widget("clock", 0)
            },
        }]);
        assert_eq!(f.text(), TEXT);
    }

    #[test]
    fn a_new_widget_goes_before_the_one_named_or_last() {
        let mut f = open(TEXT);
        f.apply([
            Op::Add {
                id: WidgetId(9),
                before: Some(WidgetId(3)),
                widget: widget("volume", 0),
            },
            Op::Add {
                id: WidgetId(10),
                before: None,
                widget: widget("tray", 3),
            },
        ]);
        let text = f.text();
        let at = |s| text.find(s).unwrap();
        assert!(
            at("volume") < at("calendar") && at("calendar") < at("tray"),
            "{text}"
        );
        assert_eq!(f.next_id(), 11);
    }

    #[test]
    fn an_op_for_a_widget_that_isnt_there_does_nothing() {
        let mut f = open(TEXT);
        f.apply([
            Op::Remove(WidgetId(7)),
            Op::Pin {
                id: WidgetId(7),
                pinned: true,
            },
        ]);
        assert_eq!(f.text(), TEXT);
    }

    #[test]
    fn a_reload_keeps_the_ids_of_widgets_still_there() {
        let mut f = open(TEXT);
        // The calendar moved, the clock went, a volume came.
        f.reload(
            KdlDocument::parse(
                "layout {\n    volume col=0 row=0 size=2\n    mystery 1\n    calendar col=0 row=2 width=4 height=4\n}\n",
            )
            .unwrap(),
        );
        assert_eq!(f.ids(), [WidgetId(4), WidgetId(2), WidgetId(3)]);
        assert_eq!(f.next_id(), 5);
    }
}
