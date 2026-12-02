//! Command: group selected nodes into a `<g>`.

use sivgo_dom::{GroupAttrs, NodeId, PresentationAttrs, SvgDocument, SvgElement, SvgNode};

use crate::command::Command;

/// Groups a set of nodes under a new `<g>` element.
///
/// The group is inserted into the parent of the first node, at the position
/// of the first node.
#[derive(Debug)]
pub struct GroupCommand {
    /// The nodes to group (in document order).
    node_ids: Vec<NodeId>,
    /// The created group node id (filled on first execute).
    group_id: Option<NodeId>,
    /// Parent and original indices of the nodes (for undo).
    original_positions: Vec<(NodeId, usize)>,
}

impl GroupCommand {
    pub fn new(node_ids: Vec<NodeId>) -> Self {
        Self {
            node_ids,
            group_id: None,
            original_positions: Vec::new(),
        }
    }

    pub fn group_id(&self) -> Option<NodeId> {
        self.group_id
    }
}

impl Command for GroupCommand {
    fn execute(&mut self, doc: &mut SvgDocument) {
        if self.node_ids.is_empty() {
            return;
        }

        // Find the parent and index of the first node.
        let first_parent = match doc.parent(self.node_ids[0]) {
            Some(p) => p,
            None => return,
        };
        let first_index = doc.child_index(self.node_ids[0]).unwrap_or(0);

        // Record original positions (before any detaching).
        self.original_positions.clear();
        for &id in &self.node_ids {
            let parent = doc.parent(id).unwrap_or(first_parent);
            let idx = doc.child_index(id).unwrap_or(0);
            self.original_positions.push((parent, idx));
        }

        // Create or re-use the group node.
        let group_id = if let Some(gid) = self.group_id {
            let node = SvgNode::new(gid, SvgElement::Group(GroupAttrs::default()));
            doc.insert_node(node);
            gid
        } else {
            let gid = doc.add_node(SvgElement::Group(GroupAttrs::default()));
            self.group_id = Some(gid);
            gid
        };

        // Insert group at first_index in first_parent.
        doc.insert_child_at(first_parent, group_id, first_index);

        // Detach each node from its current parent and reparent to group.
        for &id in &self.node_ids {
            doc.detach_node(id);
            doc.append_child(group_id, id);
        }
    }

    fn undo(&mut self, doc: &mut SvgDocument) {
        let group_id = match self.group_id {
            Some(id) => id,
            None => return,
        };

        // Move children back to their original parents and positions.
        // We process in reverse to keep indices stable.
        for (i, &id) in self.node_ids.iter().enumerate().rev() {
            doc.detach_node(id);
            if let Some(&(parent, idx)) = self.original_positions.get(i) {
                doc.insert_child_at(parent, id, idx);
            }
        }

        // Remove the group node.
        doc.remove_node(group_id);
    }

    fn description(&self) -> &str {
        "Group"
    }
}

/// Ungroups a `<g>` element, moving its children to the group's parent.
#[derive(Debug)]
pub struct UngroupCommand {
    group_id: NodeId,
    group: Option<SvgNode>,
    index: usize,
    child_presentations: Vec<(NodeId, PresentationAttrs, Option<String>)>,
}

impl UngroupCommand {
    pub fn new(group_id: NodeId) -> Self {
        Self {
            group_id,
            group: None,
            index: 0,
            child_presentations: Vec::new(),
        }
    }

    /// Group compositing, clipping and conditional processing require a shared container.
    pub fn can_ungroup(doc: &SvgDocument, id: NodeId) -> bool {
        let Some(group) = doc.get_node(id) else {
            return false;
        };
        if !matches!(group.element, SvgElement::Group(_)) || group.parent.is_none() {
            return false;
        }
        if group.xml_id.as_ref().is_some_and(|id| {
            doc.nodes().any(|(_, n)| matches!(&n.element, SvgElement::Use(a) if a.href.as_deref().and_then(|s| s.strip_prefix('#')) == Some(id.as_str())))
        }) { return false; }
        let overrides = sivgo_style::stylesheet_overrides(doc);
        let presentation = overrides.get(&id).map_or_else(
            || group.presentation.clone(),
            |stronger| group.presentation.overridden_by(stronger),
        );
        presentation.opacity.is_none_or(|v| v == 1.0)
            && presentation.mask.is_none()
            && presentation.filter.is_none()
            && presentation.clip_path.is_none()
            && presentation
                .mix_blend_mode
                .is_none_or(|mode| mode == sivgo_dom::BlendMode::Normal)
            && presentation.isolation != Some(true)
            && group.required_features.is_none()
            && group.required_extensions.is_none()
            && group.system_language.is_none()
    }
}

impl Command for UngroupCommand {
    fn execute(&mut self, doc: &mut SvgDocument) {
        if !Self::can_ungroup(doc, self.group_id) {
            return;
        }
        let group = doc.get_node(self.group_id).unwrap().clone();
        let parent = group.parent.unwrap();
        self.index = doc.child_index(self.group_id).unwrap();
        let overrides = sivgo_style::stylesheet_overrides(doc);
        let effective = overrides.get(&self.group_id).map_or_else(
            || group.presentation.clone(),
            |stronger| group.presentation.overridden_by(stronger),
        );
        self.child_presentations.clear();
        for (index, &id) in (self.index..).zip(&group.children) {
            let child = doc.get_node_mut(id).unwrap();
            let old_style = child.attributes.get("style").cloned();
            self.child_presentations
                .push((id, child.presentation.clone(), old_style.clone()));
            let own = overrides.get(&id).map_or_else(
                || child.presentation.clone(),
                |stronger| child.presentation.overridden_by(stronger),
            );
            let mut promoted = own.inheriting_from(&effective);
            if let Some(transform) = effective.transform {
                let combined = own.transform.unwrap_or_default().then(&transform);
                promoted.transform = Some(combined);
                let inline_transform = old_style.as_deref().is_some_and(|style| {
                    sivgo_style::parse_inline_style(style).contains_key("transform")
                });
                let stylesheet_transform =
                    overrides.get(&id).is_some_and(|p| p.transform.is_some());
                if inline_transform || stylesheet_transform {
                    // An inline or stylesheet transform would otherwise take
                    // precedence over the new SVG presentation attribute.
                    let style = child.attributes.entry("style".into()).or_default();
                    if !style.is_empty() && !style.ends_with(';') {
                        style.push(';');
                    }
                    style.push_str(&format!("transform:{combined}"));
                }
            }
            if effective.display == Some(sivgo_dom::Display::None) || group.hidden {
                promoted.display = Some(sivgo_dom::Display::None);
            }
            child.presentation = promoted;
            doc.detach_node(id);
            doc.insert_child_at(parent, id, index);
        }
        doc.remove_node(self.group_id);
        self.group = Some(group);
    }

    fn undo(&mut self, doc: &mut SvgDocument) {
        let Some(group) = &self.group else { return };
        let parent = group.parent.unwrap();
        doc.insert_node(group.clone());
        doc.insert_child_at(parent, self.group_id, self.index);
        for (id, previous, old_style) in &self.child_presentations {
            let child = doc.get_node_mut(*id).unwrap();
            child.presentation = previous.clone();
            match old_style {
                Some(style) => {
                    child.attributes.insert("style".into(), style.clone());
                }
                None => {
                    child.attributes.remove("style");
                }
            }
            doc.detach_node(*id);
            doc.append_child(self.group_id, *id);
        }
    }

    fn description(&self) -> &str {
        "Ungroup"
    }
}
