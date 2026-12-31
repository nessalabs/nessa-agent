use nessa_apis_core::{requests, FileRequest, Name, RequestText, TooLarge};
use nessa_apis_talk::{
    Found, Listed, Refusal, Text, MAX_ANSWER_BYTES, MAX_FILE_CHARS, MAX_METHOD_CHARS,
    MAX_SHOWN_CHARS, MAX_TEXT_BYTES, MOST_REQUESTS,
};
use nessa_folder_reader::{files, text as text_of};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

const DEEP: usize = 4;
const MOST_FILE_BYTES: u64 = 1024 * 1024;
const ROOM_FOR_THE_REST: usize = 1024;

fn is_wanted(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, ending)| matches!(ending, "http" | "rest"))
}

fn hashed(value: &impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn shown(text: &str) -> String {
    text.chars().take(MAX_SHOWN_CHARS).collect()
}

fn text_of_one(one: &FileRequest<'_>) -> Result<Text, TooLarge> {
    let RequestText {
        method,
        address,
        headers,
        body,
        body_file,
    } = one.text()?;
    Ok(Text {
        method,
        address,
        headers,
        body,
        body_file,
    })
}

fn with_ids<'a, 'f>(
    file: &str,
    all: &'a [FileRequest<'f>],
) -> impl Iterator<Item = (String, &'a FileRequest<'f>)> {
    let mut of_that_name: HashMap<&Name, usize> = HashMap::new();
    for one in all {
        *of_that_name.entry(&one.name).or_default() += 1;
    }
    let mut seen: HashMap<(&Name, &RequestText), usize> = HashMap::new();
    let ids: Vec<_> = all
        .iter()
        .map(|one| {
            if of_that_name[&one.name] == 1 {
                return hashed(&(file, &one.name));
            }
            let at = seen.entry((&one.name, one.written())).or_default();
            *at += 1;
            hashed(&(file, &one.name, one.written(), *at))
        })
        .collect();
    ids.into_iter().zip(all)
}

fn listed(file: &str, id: String, one: &FileRequest<'_>) -> Listed {
    let text = text_of_one(one).ok();
    let name = match &one.name {
        Name::Given(name) => Some(shown(name)),
        Name::Written { .. } => None,
    };
    let address = text.as_ref().map_or(one.address(), |text| &text.address);
    Listed {
        id,
        file: file.to_owned(),
        name,
        method: one.method().chars().take(MAX_METHOD_CHARS).collect(),
        address: shown(address),
        mark: hashed(&text),
    }
}

pub(crate) fn list(folder: &Path) -> Found {
    let (paths, was_all) = files(folder, DEEP, is_wanted);
    let mut found = Found {
        requests: Vec::new(),
        has_more: !was_all,
    };
    let mut room = MAX_ANSWER_BYTES - ROOM_FOR_THE_REST;
    for path in paths {
        if path.chars().nth(MAX_FILE_CHARS).is_some() {
            found.has_more = true;
            continue;
        }
        let Some(text) = text_of(folder, &path, MOST_FILE_BYTES) else {
            continue;
        };
        for (id, one) in with_ids(&path, &requests(&text)) {
            let one = listed(&path, id, one);
            let size = serde_json::to_vec(&one).map_or(usize::MAX, |bytes| bytes.len() + 1);
            if size > room || found.requests.len() == MOST_REQUESTS {
                found.has_more = true;
                return found;
            }
            room -= size;
            found.requests.push(one);
        }
    }
    found
}

pub(crate) fn text(folder: &Path, id: &str) -> Result<(Text, String), Refusal> {
    for path in files(folder, DEEP, is_wanted).0 {
        let Some(text) = text_of(folder, &path, MOST_FILE_BYTES) else {
            continue;
        };
        let all = requests(&text);
        let Some((_, one)) = with_ids(&path, &all).find(|(one, _)| one == id) else {
            continue;
        };
        let text = text_of_one(one).map_err(|_| Refusal::TooLarge)?;
        let size = serde_json::to_vec(&text).map_or(usize::MAX, |bytes| bytes.len());
        let is_small = text.method.chars().nth(MAX_METHOD_CHARS).is_none()
            && text
                .body_file
                .as_ref()
                .is_none_or(|file| file.chars().nth(MAX_FILE_CHARS).is_none());
        if size > MAX_TEXT_BYTES || !is_small {
            return Err(Refusal::TooLarge);
        }
        let mark = hashed(&Some(&text));
        return Ok((text, mark));
    }
    Err(Refusal::Gone)
}
