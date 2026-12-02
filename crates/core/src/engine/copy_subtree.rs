use std::collections::{HashMap, HashSet};

use sivgo_dom::{NodeId, Paint, SvgDocument, SvgElement, SvgNode};
use sivgo_math::Transform2D;

use super::Command;

/// Stable node identities allow later commands on a pasted child to replay
/// after undoing and redoing the paste itself.
#[derive(Debug)]
pub(super) struct CopySubtree {
    parent: NodeId,
    nodes: Vec<SvgNode>,
}

impl CopySubtree {
    pub(super) fn new(
        doc: &SvgDocument,
        root: NodeId,
        parent: NodeId,
        offset: bool,
        styles: &sivgo_style::StyleOverrides,
    ) -> Self {
        let mut nodes = doc.copy_subtree_nodes(root).expect("copy root exists");
        // The new parent and SVG IDs may stop matching source selectors.
        if !styles.is_empty() {
            for (source_id, copy) in doc.traverse_pre_order(root).into_iter().zip(&mut nodes) {
                if let Some(properties) = styles.get(&source_id) {
                    copy.presentation = copy.presentation.overridden_by(properties);
                }
            }
        }
        if offset {
            let transform = nodes[0].presentation.transform.unwrap_or_default();
            nodes[0].presentation.transform =
                Some(transform.then(&Transform2D::translate(10., 10.)));
        }
        Self { parent, nodes }
    }

    pub(super) fn commands(
        mut copies: Vec<Self>,
        used: &mut HashSet<String>,
    ) -> Vec<Box<dyn Command>> {
        let mut renamed = HashMap::new();
        let mut collisions = Vec::new();
        for node in copies.iter().flat_map(|copy| &copy.nodes) {
            if let Some(id) = &node.xml_id {
                if !used.insert(id.clone()) {
                    collisions.push(id.clone());
                }
            }
        }
        for id in collisions {
            let base = format!("{id}-copy");
            let mut candidate = base.clone();
            let mut suffix = 2;
            while !used.insert(candidate.clone()) {
                candidate = format!("{base}-{suffix}");
                suffix += 1;
            }
            renamed.insert(id, candidate);
        }
        if !renamed.is_empty() {
            for node in copies.iter_mut().flat_map(|copy| &mut copy.nodes) {
                if let Some(new) = node.xml_id.as_ref().and_then(|id| renamed.get(id)) {
                    node.xml_id = Some(new.clone());
                }
                rewrite_references(node, &renamed);
            }
        }
        copies
            .into_iter()
            .map(|copy| Box::new(copy) as Box<dyn Command>)
            .collect()
    }
}

impl Command for CopySubtree {
    fn execute(&mut self, doc: &mut SvgDocument) {
        for node in &self.nodes {
            doc.insert_node(node.clone());
        }
        doc.append_child(self.parent, self.nodes[0].id);
    }
    fn undo(&mut self, doc: &mut SvgDocument) {
        doc.remove_node(self.nodes[0].id);
    }
    fn description(&self) -> &str {
        "Copy object"
    }
    fn created_selection(&self) -> Vec<NodeId> {
        self.nodes[0]
            .element
            .is_renderable()
            .then_some(self.nodes[0].id)
            .into_iter()
            .collect()
    }
}

fn fragment(value: &mut String, renamed: &HashMap<String, String>) {
    if let Some(new) = value.strip_prefix('#').and_then(|id| renamed.get(id)) {
        *value = format!("#{new}");
    }
}

/// Change local url(...) tokens, leaving e.g. hex colours and external URLs alone.
fn urls(value: &mut String, renamed: &HashMap<String, String>) {
    let mut start = 0;
    while let Some(offset) = value[start..].find("url(") {
        let arg = start + offset + 4;
        let Some(end) = value[arg..].find(')').map(|n| n + arg) else {
            break;
        };
        let id = value[arg..end]
            .trim()
            .trim_matches(['\'', '"'])
            .strip_prefix('#');
        if let Some(new) = id.and_then(|id| renamed.get(id)) {
            value.replace_range(arg..end, &format!("#{new}"));
            start = arg + new.len() + 2;
        } else {
            start = end + 1;
        }
    }
}

fn rewrite_references(node: &mut SvgNode, renamed: &HashMap<String, String>) {
    let p = &mut node.presentation;
    for paint in [&mut p.fill, &mut p.stroke].into_iter().flatten() {
        if let Paint::Url(value) = paint {
            fragment(value, renamed);
        }
    }
    for value in [
        &mut p.clip_path,
        &mut p.mask,
        &mut p.filter,
        &mut p.marker_start,
        &mut p.marker_mid,
        &mut p.marker_end,
    ]
    .into_iter()
    .flatten()
    {
        urls(value, renamed);
    }
    let href = match &mut node.element {
        SvgElement::LinearGradient(a) => a.href.as_mut(),
        SvgElement::RadialGradient(a) => a.href.as_mut(),
        SvgElement::MeshGradient(a) => a.href.as_mut(),
        SvgElement::Pattern(a) => a.href.as_mut(),
        SvgElement::Use(a) => a.href.as_mut(),
        SvgElement::Image(a) => a.href.as_mut(),
        SvgElement::FeImage(a) => a.href.as_mut(),
        SvgElement::TextPath(a) => a.href.as_mut(),
        SvgElement::Anchor(a) => a.href.as_mut(),
        SvgElement::Path(a) => {
            if let Some(effects) = &mut a.inkscape_path_effect {
                urls(effects, renamed);
            }
            None
        }
        SvgElement::StyleElement(a) => {
            rewrite_stylesheet(&mut a.content, renamed);
            None
        }
        _ => None,
    };
    if let Some(value) = href {
        fragment(value, renamed);
    }
    for (name, value) in &mut node.attributes {
        if matches!(name.as_str(), "href" | "xlink:href") {
            fragment(value, renamed);
        }
        urls(value, renamed);
    }
}

/// Update ID selectors in the project's supported CSS rules. Match complete
/// identifier tokens and leave declaration values (including hex colors) alone.
fn rewrite_stylesheet(css: &mut String, renamed: &HashMap<String, String>) {
    urls(css, renamed);
    let mut out = String::with_capacity(css.len());
    let mut remaining = css.as_str();
    while let Some((selectors, body)) = remaining.split_once('{') {
        let Some((declarations, rest)) = body.split_once('}') else {
            break;
        };
        let mut chars = selectors.char_indices().peekable();
        let mut quote = None;
        while let Some((_, c)) = chars.next() {
            out.push(c);
            if matches!(c, '\'' | '"') {
                if quote == Some(c) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(c);
                }
            }
            if c != '#' || quote.is_some() {
                continue;
            }
            let Some(&(start, _)) = chars.peek() else {
                continue;
            };
            let mut end = start;
            while let Some(&(i, ch)) = chars.peek() {
                if !(ch.is_alphanumeric() || matches!(ch, '_' | '-')) {
                    break;
                }
                end = i + ch.len_utf8();
                chars.next();
            }
            let id = &selectors[start..end];
            out.push_str(renamed.get(id).map_or(id, String::as_str));
        }
        out.push('{');
        out.push_str(declarations);
        out.push('}');
        remaining = rest;
    }
    out.push_str(remaining);
    *css = out;
}
