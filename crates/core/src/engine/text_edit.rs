use std::collections::HashMap;

use sivgo_dom::{NodeId, SvgDocument, SvgElement};

use super::{Command, EditorEngine};

pub(super) fn direct_text(element: &SvgElement) -> Option<&str> {
    match element {
        SvgElement::Text(a) => Some(&a.text_content),
        SvgElement::TSpan(a) => Some(&a.text_content),
        SvgElement::TextPath(a) => Some(&a.text_content),
        SvgElement::FlowPara(a) => Some(&a.text_content),
        SvgElement::FlowSpan(a) => Some(&a.text_content),
        _ => None,
    }
}

#[derive(Debug)]
pub(super) struct TextLineHeightCommand {
    pub(super) id: NodeId,
    pub(super) value: Option<String>,
}

impl Command for TextLineHeightCommand {
    fn execute(&mut self, doc: &mut SvgDocument) {
        if let Some(node) = doc.get_node_mut(self.id) {
            let old = node.attributes.remove("line-height");
            if let Some(value) = self.value.take() {
                node.attributes.insert("line-height".to_string(), value);
            }
            self.value = old;
            doc.notify_attribute_changed(self.id, "line-height");
        }
    }

    fn undo(&mut self, doc: &mut SvgDocument) {
        self.execute(doc);
    }
    fn description(&self) -> &str {
        "Set text line height"
    }
}

/// Direct-text content and its interleaving with the owner's child elements.
#[derive(Debug)]
struct EditedText {
    id: NodeId,
    content: String,
    offsets: Vec<usize>,
}

#[derive(Debug)]
struct ReplaceText(Vec<EditedText>);

impl Command for ReplaceText {
    fn execute(&mut self, doc: &mut SvgDocument) {
        for edit in &mut self.0 {
            let Some(node) = doc.get_node_mut(edit.id) else {
                continue;
            };
            let text = match &mut node.element {
                SvgElement::Text(a) => &mut a.text_content,
                SvgElement::TSpan(a) => &mut a.text_content,
                SvgElement::TextPath(a) => &mut a.text_content,
                SvgElement::FlowPara(a) => &mut a.text_content,
                SvgElement::FlowSpan(a) => &mut a.text_content,
                _ => continue,
            };
            std::mem::swap(text, &mut edit.content);
            std::mem::swap(&mut node.text_offsets, &mut edit.offsets);
            doc.notify_attribute_changed(edit.id, "text");
        }
    }
    fn undo(&mut self, doc: &mut SvgDocument) {
        self.execute(doc);
    }
    fn description(&self) -> &str {
        "Edit text"
    }
}

impl EditorEngine {
    fn visit_text<'a>(&'a self, id: NodeId, visit: &mut impl FnMut(NodeId, usize, &'a str)) {
        let Some(node) = self.document.get_node(id) else {
            return;
        };
        let text = direct_text(&node.element);
        for slot in 0..=node.children.len() {
            if let Some(text) = text {
                visit(id, slot, node.text_at(text, slot));
            }
            if let Some(&child) = node.children.get(slot) {
                self.visit_text(child, visit);
            }
        }
    }

    pub(super) fn collect_plain_text(&self, id: NodeId, out: &mut String) {
        self.visit_text(id, &mut |_, _, text| out.push_str(text));
    }

    /// Replace the changed range of the displayed string, retaining the spans
    /// and styling of its untouched prefix and suffix.
    pub fn set_selected_text_content(&mut self, content: String) -> bool {
        let Some(id) = self.selected_text_node_id() else {
            return false;
        };
        let mut old = String::new();
        self.collect_plain_text(id, &mut old);
        if old == content {
            return true;
        }

        let prefix: usize = old
            .chars()
            .zip(content.chars())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c.len_utf8())
            .sum();
        let suffix: usize = old[prefix..]
            .chars()
            .rev()
            .zip(content[prefix..].chars().rev())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c.len_utf8())
            .sum();
        let mut insertion = Some(&content[prefix..content.len() - suffix]);
        let end = old.len() - suffix;
        let mut position = 0;
        let mut edits = HashMap::new();
        self.visit_text(id, &mut |owner, slot, text| {
            let edit = edits.entry(owner).or_insert_with(|| EditedText {
                id: owner,
                content: String::new(),
                offsets: Vec::new(),
            });
            let next = position + text.len();
            let prefix_len = prefix.saturating_sub(position).min(text.len());
            let suffix_start = end.saturating_sub(position).min(text.len());
            edit.content.push_str(&text[..prefix_len]);
            if (position <= prefix && prefix < next) || (next == old.len() && prefix == next) {
                if let Some(replacement) = insertion.take() {
                    edit.content.push_str(replacement);
                }
            }
            edit.content.push_str(&text[suffix_start..]);
            if slot < self.document.children(owner).len() {
                edit.offsets.push(edit.content.len());
            }
            position = next;
        });
        let changed = edits
            .into_values()
            .filter(|edit| {
                let node = self.document.get_node(edit.id).unwrap();
                direct_text(&node.element) != Some(edit.content.as_str())
                    || node.text_offsets != edit.offsets
            })
            .collect();
        self.execute(Box::new(ReplaceText(changed)));
        true
    }
}
