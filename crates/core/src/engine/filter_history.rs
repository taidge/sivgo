use sivgo_dom::{DefsAttrs, NodeId, SvgDocument, SvgElement, SvgNode};

use super::{Command, EditorEngine, EngineFilterPrimitiveEntry};

/// Only the referenced filter subtree and the object's filter reference belong
/// to this history entry. Preserve node identities across undo and redo.
#[derive(Debug)]
struct FilterState {
    nodes: Vec<SvgNode>,
    index: usize,
    reference: Option<String>,
    attribute: Option<String>,
}

impl FilterState {
    fn capture(doc: &SvgDocument, target: NodeId) -> Self {
        let node = doc.get_node(target).expect("selected filter target");
        let filter = EditorEngine::selected_filter_node_id_in_doc(doc, target);
        let nodes = filter
            .into_iter()
            .flat_map(|id| doc.traverse_pre_order(id))
            .filter_map(|id| doc.get_node(id).cloned())
            .collect();
        Self {
            nodes,
            index: filter.and_then(|id| doc.child_index(id)).unwrap_or(0),
            reference: node.presentation.filter.clone(),
            attribute: node.attributes.get("filter").cloned(),
        }
    }

    fn restore(self, doc: &mut SvgDocument, target: NodeId) {
        if let Some(filter) = self.nodes.first() {
            let (id, parent) = (filter.id, filter.parent);
            for node in self.nodes {
                doc.insert_node(node);
            }
            if let Some(parent) = parent {
                doc.insert_child_at(parent, id, self.index);
            }
        }
        let node = doc.get_node_mut(target).unwrap();
        node.presentation.filter = self.reference;
        if let Some(value) = self.attribute {
            node.attributes.insert("filter".into(), value);
        } else {
            node.attributes.remove("filter");
        }
        doc.notify_attribute_changed(target, "filter");
    }
}

#[derive(Debug)]
pub(super) struct EditFilterCommand {
    description: String,
    target: NodeId,
    entries: Option<Vec<EngineFilterPrimitiveEntry>>,
    previous: Option<FilterState>,
    /// The defs container created by this command, if any.
    created_defs: Option<(NodeId, NodeId, usize)>,
}

impl Command for EditFilterCommand {
    fn execute(&mut self, doc: &mut SvgDocument) {
        if let Some(entries) = self.entries.take() {
            self.previous = Some(FilterState::capture(doc, self.target));
            let existing_defs = EditorEngine::find_defs(doc);
            EditorEngine::rebuild_filter_in_doc(doc, self.target, &entries);
            if existing_defs.is_none() {
                self.created_defs = EditorEngine::find_defs(doc)
                    .and_then(|id| Some((id, doc.parent(id)?, doc.child_index(id)?)));
            }
            doc.notify_attribute_changed(self.target, "filter");
        } else {
            self.swap(doc);
        }
    }
    fn undo(&mut self, doc: &mut SvgDocument) {
        self.swap(doc);
    }
    fn description(&self) -> &str {
        &self.description
    }
}

impl EditFilterCommand {
    pub(super) fn new(
        description: &str,
        target: NodeId,
        entries: Vec<EngineFilterPrimitiveEntry>,
    ) -> Self {
        Self {
            description: description.to_owned(),
            target,
            entries: Some(entries),
            previous: None,
            created_defs: None,
        }
    }

    fn swap(&mut self, doc: &mut SvgDocument) {
        let current = FilterState::capture(doc, self.target);
        if let Some(filter) = current.nodes.first() {
            doc.remove_node(filter.id);
        }
        let state = self.previous.replace(current).unwrap();
        if let Some((id, parent, index)) = self.created_defs {
            if state.nodes.is_empty() {
                if doc.children(id).is_empty() {
                    doc.remove_node(id);
                }
            } else if doc.get_node(id).is_none() {
                doc.insert_node(SvgNode::new(id, SvgElement::Defs(DefsAttrs)));
                doc.insert_child_at(parent, id, index);
            }
        }
        state.restore(doc, self.target);
    }
}
