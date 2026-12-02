//! Inline text and nested spans in document order.
use std::borrow::Cow;

use sivgo_dom::{NodeId, PresentationAttrs, SvgDocument, SvgElement};

pub(super) struct Run<'a> {
    pub owner: NodeId,
    pub text: Cow<'a, str>,
    pub first: bool,
    pub style: PresentationAttrs,
}

#[derive(Default)]
struct Whitespace {
    seen_text: bool,
    pending: bool,
}

impl Whitespace {
    fn normalize<'a>(&mut self, raw: &'a str, preserve: bool) -> Cow<'a, str> {
        if raw.is_empty() {
            return Cow::Borrowed(raw);
        }
        if preserve {
            self.seen_text = true;
            let pending = std::mem::take(&mut self.pending);
            return if pending {
                Cow::Owned(format!(" {raw}"))
            } else {
                Cow::Borrowed(raw)
            };
        }
        if !self.pending && !raw.contains([' ', '\t', '\n', '\r']) {
            self.seen_text = true;
            return Cow::Borrowed(raw);
        }
        let mut normalized = String::with_capacity(raw.len());
        for c in raw.chars() {
            if matches!(c, ' ' | '\t' | '\n' | '\r') {
                self.pending = self.seen_text;
            } else {
                if self.pending {
                    normalized.push(' ');
                    self.pending = false;
                }
                normalized.push(c);
                self.seen_text = true;
            }
        }
        Cow::Owned(normalized)
    }
}

pub(super) fn ordered<'a>(
    doc: &'a SvgDocument,
    id: NodeId,
    inherited: &PresentationAttrs,
) -> Vec<Run<'a>> {
    let mut runs = Vec::new();
    let preserve = doc
        .ancestors(id)
        .iter()
        .find_map(|&id| doc.get_node(id)?.attributes.get("xml:space"))
        .is_some_and(|value| value == "preserve");
    collect(
        doc,
        id,
        inherited,
        preserve,
        &mut Whitespace::default(),
        &mut runs,
    );
    runs
}

fn collect<'a>(
    doc: &'a SvgDocument,
    id: NodeId,
    inherited: &PresentationAttrs,
    preserve: bool,
    whitespace: &mut Whitespace,
    out: &mut Vec<Run<'a>>,
) {
    let Some(node) = doc.get_node(id) else { return };
    let (text, family, size, weight, font_style, anchor) = match &node.element {
        SvgElement::Text(a) => (
            &a.text_content,
            &a.font_family,
            a.font_size,
            a.font_weight,
            a.font_style,
            a.text_anchor,
        ),
        SvgElement::TSpan(a) => (
            &a.text_content,
            &a.font_family,
            a.font_size,
            a.font_weight,
            a.font_style,
            a.text_anchor,
        ),
        _ => return,
    };
    let mut style = if matches!(node.element, SvgElement::Text(_)) {
        inherited.clone()
    } else {
        node.presentation.inheriting_from(inherited)
    };
    if let Some(family) = family {
        style.font_family = Some(family.clone());
    }
    style.font_size = size.or(style.font_size);
    style.font_style = font_style.or(style.font_style);
    style.font_weight = weight.or(style.font_weight);
    style.text_anchor = anchor.or(style.text_anchor);
    let preserve = node
        .attributes
        .get("xml:space")
        .map_or(preserve, |v| v == "preserve");
    for slot in 0..=node.children.len() {
        let part = whitespace.normalize(node.text_at(text, slot), preserve);
        if slot == 0 || !part.is_empty() {
            out.push(Run {
                owner: id,
                text: part,
                first: slot == 0,
                style: style.clone(),
            });
        }
        if let Some(&child) = node.children.get(slot) {
            collect(doc, child, &style, preserve, whitespace, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_runs_preserve_paint_and_collapse_default_whitespace_across_spans() {
        let doc = sivgo_dom::parse_svg(r#"<svg><text id="t"> A <tspan fill="red"> B<tspan>C</tspan> D</tspan>  E </text></svg>"#).unwrap();
        let runs = ordered(
            &doc,
            doc.find_by_xml_id("t").unwrap(),
            &PresentationAttrs::default(),
        );
        assert_eq!(
            runs.iter().map(|r| r.text.as_ref()).collect::<Vec<_>>(),
            ["A", " B", "C", " D", " E"]
        );
        assert!(
            matches!(runs[2].style.fill, Some(sivgo_dom::Paint::Color(c)) if c.r == 255 && c.g == 0)
        );
    }
}
