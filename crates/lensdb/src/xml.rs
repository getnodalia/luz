//! A small, bounded XML tree reader for lensfun-format database files.

use nodalia_xml::{Event, Limits, Options};

use crate::Error;

const MAX_NODES: usize = 500_000;
const MAX_DEPTH: usize = 32;

#[derive(Debug, Default)]
pub(crate) struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    pub fn num(&self, k: &str) -> Option<f64> {
        self.attr(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite())
    }
    pub fn kids<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }
    pub fn kid(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    pub fn kid_text(&self, name: &str) -> Option<&str> {
        self.kid(name).map(|n| n.text.trim()).filter(|t| !t.is_empty())
    }
}

pub(crate) fn parse(s: &str) -> Result<Node, Error> {
    // Events enforce depth and attribute budgets. Input bytes and the number of
    // retained elements are the responsibility of the consumer.
    if s.len() as u64 > crate::MAX_FILE_BYTES {
        return Err(Error::TooLarge);
    }
    let mut reader =
        Options { limits: Limits { max_depth: MAX_DEPTH, ..Limits::DEFAULT }, strict_end_tags: true, ..Options::default() }.events(s.as_bytes());
    let mut stack = vec![Node { name: "#root".into(), ..Default::default() }];
    let mut count = 0usize;
    loop {
        let event = match reader.next() {
            Ok(Some(event)) => event,
            Ok(None) => break,
            // LensDb accepts a file cut off between complete tokens. Never
            // recover a mismatched tag or a token truncated in its middle.
            Err(nodalia_xml::Error::Syntax { at, msg }) if at == s.len() && msg == "an element is not closed" => break,
            Err(e) if e.is_limit() => return Err(Error::TooLarge),
            Err(e) => return Err(Error::Xml(e.to_string())),
        };
        match event {
            Event::Start { name, attrs } => {
                count += 1;
                if count > MAX_NODES {
                    return Err(Error::TooLarge);
                }
                stack.push(Node { name, attrs, ..Default::default() });
            }
            Event::End { .. } => close(&mut stack),
            Event::Text(text) | Event::CData(text) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&text);
                }
            }
            Event::Pi { .. } | Event::Comment(_) => {}
        }
    }
    while stack.len() > 1 {
        close(&mut stack);
    }
    stack.pop().ok_or_else(|| Error::Xml("empty document".into()))
}

fn close(stack: &mut Vec<Node>) {
    if stack.len() > 1
        && let Some(n) = stack.pop()
        && let Some(p) = stack.last_mut()
    {
        p.children.push(n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_and_cdata_are_decoded_once() {
        let root = parse(r#"<lens maker="A &amp; B">X&#65;<![CDATA[&amp;]]>&#x41;</lens>"#).unwrap();
        let lens = root.kid("lens").unwrap();
        assert_eq!(lens.attr("maker"), Some("A & B"));
        assert_eq!(lens.text, "XA&amp;A");
    }

    #[test]
    fn entity_rejects_signed_numeric_references() {
        use nodalia_xml::entity;
        assert_eq!(entity("#+65"), None);
        assert_eq!(entity("#x+41"), None);
        assert_eq!(entity("#65"), Some('A'));
        assert_eq!(entity("#x41"), Some('A'));
        // A malformed reference stays literal and must never turn into an extra A.
        let root = parse("<a>&#+65;:&#x+41;:&#65;:&#x41;</a>").unwrap();
        assert_eq!(root.kid_text("a"), Some("&#+65;:&#x+41;:A:A"));
    }

    #[test]
    fn rejects_excess_attributes_and_oversized_memory_inputs() {
        let attributes = " a='1'".repeat(Limits::DEFAULT.max_attrs + 1);
        assert!(matches!(parse(&format!("<a{attributes}/>")), Err(Error::TooLarge)));
        let oversized = " ".repeat(crate::MAX_FILE_BYTES as usize + 1);
        assert!(matches!(parse(&oversized), Err(Error::TooLarge)));
    }

    #[test]
    fn capped_reader_distinguishes_truncation_from_mismatched_tags() {
        assert!(parse("<lens><model>Test").is_ok());
        assert!(matches!(parse("<lens><model></lens>"), Err(Error::Xml(_))));
        assert!(matches!(parse("<lens><model"), Err(Error::Xml(_))));
        assert!(parse(&"<a>".repeat(MAX_DEPTH)).is_ok());
        assert!(matches!(parse(&"<a>".repeat(MAX_DEPTH + 1)), Err(Error::TooLarge)));
    }
}
