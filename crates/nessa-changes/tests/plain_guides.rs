use crate::application::{GuideShape, GuideStore, StoreFuture, StoredGuide};
use crate::domain::{GuideOutline, GuideRef, SequenceOutline};
use serde_json::Value;
use std::path::Path;

pub const REFUSED_TITLE: &str = "refused by the published shape";

pub struct PlainGuides;

impl GuideShape for PlainGuides {
    fn accepts(&self, guide: &Value) -> bool {
        guide["overview"]["title"]
            .as_str()
            .is_some_and(|title| title != REFUSED_TITLE)
    }

    fn outline(&self, guide: &Value) -> Option<GuideOutline> {
        let parts = guide["parts"].as_array()?;
        let smaller = &guide["smaller"];
        let refs = parts
            .iter()
            .chain(items(&smaller["groups"]))
            .flat_map(|holder| items(&holder["files"]))
            .map(|file| GuideRef {
                path: text(&file["path"]),
                lines: file["lines"]["start"]
                    .as_u64()
                    .zip(file["lines"]["end"].as_u64()),
            })
            .collect();
        let flow = &guide["overview"]["flow"];
        let sequences = [&flow["before"], &flow["after"]]
            .into_iter()
            .filter(|sequence| sequence.is_object())
            .map(|sequence| SequenceOutline {
                actors: items(&sequence["actors"])
                    .map(|actor| text(&actor["id"]))
                    .collect(),
                steps: items(&sequence["steps"])
                    .map(|step| (text(&step["from"]), text(&step["to"])))
                    .collect(),
            })
            .collect();
        Some(GuideOutline {
            parts: parts.len(),
            refs,
            sequences,
            rest: smaller["rest"].is_object(),
        })
    }
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

pub struct NoGuides;

impl GuideStore for NoGuides {
    fn guide<'a>(&'a self, _: &'a Path) -> StoreFuture<'a, Option<StoredGuide>> {
        Box::pin(async { Ok(None) })
    }

    fn put<'a>(&'a self, _: &'a Path, _: StoredGuide) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn forget_written_by<'a>(&'a self, _: &'a str) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}
