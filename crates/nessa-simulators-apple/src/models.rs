use std::{collections::HashMap, path::Path, sync::Mutex, sync::PoisonError};

use nessa_simulators::domain::Model;
use plist::{Dictionary, Value};

#[derive(Default)]
pub struct Models(Mutex<HashMap<String, Option<Model>>>);

impl Models {
    pub(crate) fn told(&self, identifier: &str) -> Option<Option<Model>> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(identifier).cloned()
    }

    pub(crate) fn learn(&self, all: impl IntoIterator<Item = (String, Option<Model>)>) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.extend(all);
    }
}

fn number(value: Option<&Value>) -> Option<u32> {
    let value = value?;
    let whole = value.as_unsigned_integer();
    let number = whole.or_else(|| value.as_real().map(|real| real.round() as u64));
    u32::try_from(number?).ok().filter(|number| *number > 0)
}

fn upright(width: u32, height: u32) -> (u32, u32) {
    (width.min(height), width.max(height))
}

fn is_touched(display: &Dictionary) -> bool {
    let text = |key| display.get(key).and_then(Value::as_string);
    text("displayType") == Some("integrated")
        && display.get("hasDigitizer").and_then(Value::as_boolean) == Some(true)
        && text("chromeIdentifier").is_some_and(|name| !name.is_empty())
}

fn screens(capabilities: &Value) -> Vec<(u32, u32)> {
    let root = capabilities.as_dictionary();
    let inside = root.and_then(|root| root.get("capabilities")?.as_dictionary());
    let displays = inside
        .or(root)
        .and_then(|told| told.get("displays")?.as_array());
    let mut screens: Vec<(u32, u32)> = displays
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .filter(|display| is_touched(display))
        .filter_map(|display| {
            Some(upright(
                number(display.get("width"))?,
                number(display.get("height"))?,
            ))
        })
        .collect();
    screens.sort_by_key(|(width, height)| u64::from(*width) * u64::from(*height));
    screens
}

fn main_screen(profile: &Value) -> Option<(u32, u32)> {
    let told = profile.as_dictionary()?;
    Some(upright(
        number(told.get("mainScreenWidth"))?,
        number(told.get("mainScreenHeight"))?,
    ))
}

pub(crate) fn model_in(bundle: &Path, name: String) -> Option<Model> {
    let file = |name: &str| {
        let path = bundle.join("Contents").join("Resources").join(name);
        Value::from_file(path).ok()
    };
    let screens = file("capabilities.plist").map_or_else(Vec::new, |told| screens(&told));
    let (width, height) = match screens.first() {
        Some(outside) => *outside,
        None => main_screen(&file("profile.plist")?)?,
    };
    Some(Model {
        name,
        width,
        height,
        folds: screens.len() == 2,
    })
}
