const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Element {
    pub name: String,
    pub text: String,
    pub children: Vec<Element>,
}

impl Element {
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    fn listed<'a>(
        &'a self,
        set: &str,
        entry: &'static str,
    ) -> impl Iterator<Item = &'a Element> {
        self.child(set)
            .into_iter()
            .flat_map(move |set| set.children.iter().filter(move |child| child.name == entry))
    }

    pub fn items<'a>(&'a self, set: &str) -> impl Iterator<Item = &'a Element> {
        self.listed(set, "item")
    }

    pub fn members<'a>(&'a self, set: &str) -> impl Iterator<Item = &'a Element> {
        self.listed(set, "member")
    }

    pub fn text_of(&self, name: &str) -> &str {
        self.child(name).map_or("", |child| child.text.trim())
    }
}

fn unescape(text: &str) -> Option<String> {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        plain.push_str(&rest[..at]);
        let end = rest[at..].find(';')? + at;
        let entity = &rest[at + 1..end];
        plain.push(match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = match entity.strip_prefix("#x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => entity.strip_prefix('#')?.parse().ok()?,
                };
                char::from_u32(code)?
            }
        });
        rest = &rest[end + 1..];
    }
    plain.push_str(rest);
    Some(plain)
}

pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn tag_name(inside: &str) -> Option<&str> {
    let name = inside.split_whitespace().next()?;
    (!name.is_empty()).then_some(name)
}

pub fn parse(text: &str) -> Option<Element> {
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let before = &rest[..open];
        match stack.last_mut() {
            Some(element) => element.text.push_str(&unescape(before)?),
            None if before.trim().is_empty() => {}
            None => return None,
        }
        rest = &rest[open..];
        if let Some(after) = rest.strip_prefix("<?") {
            rest = &after[after.find("?>")? + 2..];
        } else if let Some(after) = rest.strip_prefix("<!--") {
            rest = &after[after.find("-->")? + 3..];
        } else if let Some(after) = rest.strip_prefix("<![CDATA[") {
            let end = after.find("]]>")?;
            stack.last_mut()?.text.push_str(&after[..end]);
            rest = &after[end + 3..];
        } else if rest.starts_with("<!") {
            return None;
        } else {
            let end = rest.find('>')?;
            let inside = &rest[1..end];
            rest = &rest[end + 1..];
            if let Some(name) = inside.strip_prefix('/') {
                let element = stack.pop()?;
                if element.name != name.trim() {
                    return None;
                }
                match stack.last_mut() {
                    Some(parent) => parent.children.push(element),
                    None if root.is_none() => root = Some(element),
                    None => return None,
                }
            } else {
                let (inside, closed) = match inside.strip_suffix('/') {
                    Some(inside) => (inside, true),
                    None => (inside, false),
                };
                if root.is_some() || stack.len() >= MAX_DEPTH {
                    return None;
                }
                let element = Element {
                    name: tag_name(inside)?.to_owned(),
                    ..Element::default()
                };
                if !closed {
                    stack.push(element);
                } else {
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(element),
                        None => root = Some(element),
                    }
                }
            }
        }
    }
    if !stack.is_empty() || !rest.trim().is_empty() {
        return None;
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_reads_as_a_tree() {
        let root = parse(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<DescribeInstancesResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/">
  <requestId>r-1</requestId>
  <reservationSet>
    <item>
      <instancesSet>
        <item>
          <instanceId>i-0a</instanceId>
          <instanceState><code>16</code><name>running</name></instanceState>
          <tagSet>
            <item><key>nessa_key</key><value>a &amp; b &#60;c&#x3e;</value></item>
            <item><key>empty</key><value/></item>
          </tagSet>
        </item>
      </instancesSet>
    </item>
  </reservationSet>
  <nextToken/>
</DescribeInstancesResponse>"#,
        )
        .unwrap();
        assert_eq!(root.name, "DescribeInstancesResponse");
        assert_eq!(root.text_of("requestId"), "r-1");
        assert_eq!(root.text_of("nextToken"), "");
        let instance = root
            .items("reservationSet")
            .flat_map(|reservation| reservation.items("instancesSet"))
            .next()
            .unwrap();
        assert_eq!(instance.text_of("instanceId"), "i-0a");
        assert_eq!(
            instance.child("instanceState").unwrap().text_of("name"),
            "running"
        );
        let tags: Vec<(&str, &str)> = instance
            .items("tagSet")
            .map(|tag| (tag.text_of("key"), tag.text_of("value")))
            .collect();
        assert_eq!(tags, vec![("nessa_key", "a & b <c>"), ("empty", "")]);
    }

    #[test]
    fn what_is_escaped_reads_back() {
        let text = "a<b>&\"c\"'d'";
        let document = format!("<v>{}</v>", escape(text));
        assert_eq!(parse(&document).unwrap().text, text);
    }

    #[test]
    fn a_broken_document_is_not_a_tree() {
        for text in [
            "",
            "plain",
            "<a>",
            "<a></b>",
            "<a></a><b></b>",
            "<a>&nope;</a>",
            "<a>&amp</a>",
            "<!DOCTYPE a><a/>",
            "<a></a>trailing",
            "</a>",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        let deep = "<a>".repeat(MAX_DEPTH + 1) + &"</a>".repeat(MAX_DEPTH + 1);
        assert_eq!(parse(&deep), None);
    }
}
