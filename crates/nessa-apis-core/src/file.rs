use crate::values::{TooLarge, Values};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

const LOWER_METHODS: [&str; 7] = ["get", "head", "post", "put", "patch", "delete", "options"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestText {
    pub method: String,
    pub address: String,
    pub headers: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_file: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Name {
    Given(String),
    Written { method: String, address: String },
}

#[derive(Debug)]
pub struct FileRequest<'a> {
    pub name: Name,
    written: RequestText,
    values: Rc<Values<'a>>,
}

impl FileRequest<'_> {
    pub fn method(&self) -> &str {
        &self.written.method
    }

    pub fn address(&self) -> &str {
        &self.written.address
    }

    pub fn text(&self) -> Result<RequestText, TooLarge> {
        let mut filling = self.values.filling();
        let mut text = RequestText {
            method: self.written.method.clone(),
            address: filling.fill(&self.written.address)?,
            headers: filling.fill(&self.written.headers)?,
            body: filling.fill(&self.written.body)?,
            body_file: match &self.written.body_file {
                Some(file) => Some(filling.fill(file)?),
                None => None,
            },
        };
        if text.address.starts_with('/') {
            if let Some(host) = host(&text.headers) {
                text.address = format!("http://{host}{}", text.address);
            }
        }
        Ok(text)
    }
}

pub fn requests(text: &str) -> Vec<FileRequest<'_>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut values = Values::default();
    let mut found = Vec::new();
    let mut title = None;
    let mut block: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.starts_with("###") {
            found.extend(read(title, &block, &mut values));
            block.clear();
            title = Some(line.trim_start_matches('#').trim()).filter(|title| !title.is_empty());
        } else {
            block.push(line);
        }
    }
    found.extend(read(title, &block, &mut values));
    let values = Rc::new(values);
    found
        .into_iter()
        .map(|(name, written)| FileRequest {
            name,
            written,
            values: values.clone(),
        })
        .collect()
}

fn read<'a>(
    title: Option<&str>,
    block: &[&'a str],
    values: &mut Values<'a>,
) -> Option<(Name, RequestText)> {
    let mut lines = block.iter().copied().peekable();
    let mut given = title.map(str::to_owned);
    let (method, mut address) = loop {
        let line = lines.next()?.trim();
        if let Some(comment) = comment(line) {
            if let Some(name) = comment.strip_prefix("@name") {
                let name = name.trim_start_matches([' ', '\t', '=']).trim_end();
                if !name.is_empty() {
                    given = Some(name.to_owned());
                }
            }
        } else if line.starts_with("< {%") {
            let mut script = Some(line);
            while script.is_some_and(|line| !line.contains("%}")) {
                script = lines.next();
            }
        } else if !line.is_empty() && !values.learn(line) {
            if let Some(started) = request_line(line) {
                break started;
            }
        }
    };
    while let Some(line) = lines.next_if(|line| goes_on(line)) {
        address.push_str(line.trim());
    }
    let address = without_version(&address).to_owned();
    let mut headers: Vec<&str> = Vec::new();
    for line in lines.by_ref() {
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if comment(line).is_none() {
            headers.push(line);
        }
    }
    let body: Vec<&str> = lines.take_while(|line| !is_for_the_answer(line)).collect();
    let body_file = body.iter().find_map(|line| from_a_file(line));
    let body = match body_file {
        Some(_) => String::new(),
        None => body.join("\n").trim_end_matches(['\n', '\r']).to_owned(),
    };
    let name = given.map_or_else(
        || Name::Written {
            method: method.clone(),
            address: address.clone(),
        },
        Name::Given,
    );
    Some((
        name,
        RequestText {
            method,
            address,
            headers: headers.join("\n"),
            body,
            body_file,
        },
    ))
}

fn comment(line: &str) -> Option<&str> {
    let comment = line.strip_prefix('#').or_else(|| line.strip_prefix("//"))?;
    Some(comment.trim_start())
}

fn request_line(line: &str) -> Option<(String, String)> {
    if let Some((method, address)) = line.split_once(char::is_whitespace) {
        let is_method = method.bytes().all(|letter| letter.is_ascii_uppercase())
            || LOWER_METHODS.contains(&method.to_ascii_lowercase().as_str());
        if is_method && !address.trim().is_empty() {
            return Some((method.to_ascii_uppercase(), address.trim().to_owned()));
        }
    }
    let address = without_version(line);
    let is_address = address.contains("://") || !address.contains(char::is_whitespace);
    is_address.then(|| ("GET".to_owned(), line.to_owned()))
}

fn without_version(address: &str) -> &str {
    match address.rsplit_once(char::is_whitespace) {
        Some((before, last)) if last.starts_with("HTTP/") => before.trim_end(),
        _ => address,
    }
}

fn goes_on(line: &str) -> bool {
    let text = line.trim_start();
    let is_indented = text.len() < line.len();
    text.starts_with(['?', '&'])
        || (is_indented && text.starts_with('/') && !text.starts_with("//"))
}

fn is_for_the_answer(line: &str) -> bool {
    line.starts_with("> {%")
        || (line.starts_with("> ") && line.trim_end().ends_with(".js"))
        || line.starts_with(">> ")
        || line.starts_with(">>! ")
        || line.starts_with("<> ")
}

fn from_a_file(line: &str) -> Option<String> {
    let rest = line.strip_prefix('<')?;
    let (kind, file) = rest.split_once(char::is_whitespace)?;
    let is_reference = kind.is_empty() || kind.starts_with('@');
    let file = file.trim();
    (is_reference && !file.is_empty()).then(|| file.to_owned())
}

fn host(headers: &str) -> Option<&str> {
    headers.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let value = value.trim();
        (name.trim().eq_ignore_ascii_case("host") && !value.is_empty()).then_some(value)
    })
}
