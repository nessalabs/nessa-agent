use std::sync::Arc;

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSRunningApplication;

use crate::ask::domain::Modifiers;
use crate::ask::infrastructure::macos::{down, presses};
use crate::card::domain::Point;
use crate::clicking::application::{Press, Thing};
use crate::clicking::domain::{plain, Role, Seen};
use crate::permission_grant::infrastructure::may_use_accessibility;
use crate::typing::domain::Cannot;
use crate::typing::infrastructure::element::{is_secret_typed, Element};
use crate::typing::infrastructure::macos::clicks;

const CLIMB: usize = 6;
const MOST_PARENTS: usize = 60;
const MOST_PARTS: usize = 60;
const DEEP: usize = 8;
const NESSA: &str = "so.nessa";
const SETTINGS: [&str; 2] = ["com.apple.systempreferences", "com.apple.Passwords"];
const ASKS_FOR_MACOS: [&str; 4] = [
    "com.apple.SecurityAgent",
    "com.apple.UserNotificationCenter",
    "com.apple.coreservices.uiagent",
    "com.apple.LocalAuthentication.UIAgent",
];
const WINDOW_BUTTONS: [&str; 4] = [
    "AXCloseButton",
    "AXMinimizeButton",
    "AXZoomButton",
    "AXFullScreenButton",
];
const SWITCHES: [&str; 2] = ["AXToggle", "AXSwitch"];
const DIALOGS: [&str; 5] = [
    "AXDialog",
    "AXSystemDialog",
    "AXApplicationDialog",
    "AXApplicationAlertDialog",
    "AXApplicationAlert",
];
const NOTHING_DONE: [i32; 3] = [-25_202, -25_206, -25_211];
const NOT_KNOWN: &str = "";

struct AppThing {
    element: Element,
    is_settings: bool,
}

fn says(element: &Element, name: &str) -> Result<String, Cannot> {
    Ok(element.text(name)?.unwrap_or_else(|| NOT_KNOWN.into()))
}

fn role_of(element: &Element) -> Result<Option<Role>, Cannot> {
    let subrole = says(element, "AXSubrole")?;
    let role = match says(element, "AXRole")?.as_str() {
        "AXButton" if !SWITCHES.contains(&subrole.as_str()) => Some(Role::Button),
        "AXLink" => Some(Role::Link),
        "AXRadioButton" if subrole == "AXTabButton" => Some(Role::Tab),
        "AXRadioButton" => {
            let group = element.parent()?;
            let group = group.map(|group| says(&group, "AXRole")).transpose()?;
            (group.as_deref() == Some("AXTabGroup")).then_some(Role::Tab)
        }
        _ => None,
    };
    Ok(role.filter(|_| element.can_be_pressed().unwrap_or(false)))
}

struct Words {
    left: usize,
    said: Vec<String>,
}

fn words_in(element: &Element, deep: usize, into: &mut Words) -> Result<(), Cannot> {
    let parts = element.children(into.left + 1)?;
    if !parts.is_empty() && deep == 0 || parts.len() > into.left {
        return Err(Cannot::NotShown);
    }
    into.left -= parts.len();
    for part in parts {
        let name = match says(&part, "AXRole")?.as_str() {
            "AXStaticText" => says(&part, "AXValue")?,
            "AXImage" => says(&part, "AXDescription")?,
            _ => String::new(),
        };
        if !name.is_empty() {
            into.said.push(name);
        } else {
            words_in(&part, deep - 1, into)?;
        }
    }
    Ok(())
}

fn name_of(element: &Element) -> Result<String, Cannot> {
    for said in ["AXTitle", "AXDescription"] {
        let name = plain(&says(element, said)?);
        if !name.is_empty() {
            return Ok(name);
        }
    }
    if let Some(label) = element.named_by()? {
        let name = plain(&says(&label, "AXValue")?);
        if !name.is_empty() {
            return Ok(name);
        }
    }
    let mut words = Words {
        left: MOST_PARTS,
        said: Vec::new(),
    };
    words_in(element, DEEP, &mut words)?;
    Ok(plain(&words.said.join(" ")))
}

fn around(element: &Element) -> Result<(bool, String), Cannot> {
    let mut at = Some(element.clone());
    let mut is_in_dialog = false;
    for _ in 0..MOST_PARENTS {
        let Some(each) = at else { break };
        let role = says(&each, "AXRole")?;
        let subrole = says(&each, "AXSubrole")?;
        is_in_dialog |= role == "AXSheet" || DIALOGS.contains(&subrole.as_str());
        if role == "AXWindow" {
            return Ok((is_in_dialog, says(&each, "AXTitle")?));
        }
        at = each.parent()?;
    }
    Ok((true, String::new()))
}

fn may_look() -> Result<(), Cannot> {
    if !may_use_accessibility() {
        Err(Cannot::NotAllowed)
    } else if is_secret_typed() {
        Err(Cannot::Private)
    } else {
        Ok(())
    }
}

impl Thing for AppThing {
    fn now(&self) -> Result<Seen, Cannot> {
        autoreleasepool(|_| {
            let role = role_of(&self.element)?.ok_or(Cannot::Moved)?;
            let subrole = says(&self.element, "AXSubrole")?;
            let (is_in_dialog, window) = around(&self.element)?;
            let is_window_button = WINDOW_BUTTONS.contains(&subrole.as_str());
            let seen = Seen {
                name: name_of(&self.element)?,
                role,
                is_guarded: is_in_dialog || is_window_button || self.is_settings,
                is_on: self.element.is_true("AXEnabled")? != Some(false),
                window,
                frame: self.element.frame()?.ok_or(Cannot::NothingThere)?,
            };
            may_look().map(|()| seen)
        })
    }

    fn press(&self) -> Press {
        match self.element.press() {
            0 => Press::Taken,
            error if NOTHING_DONE.contains(&error) => Press::Refused,
            _ => Press::Unsure,
        }
    }
}

pub(super) fn thing_at(process: i32, spot: Point) -> Result<Arc<dyn Thing>, Cannot> {
    autoreleasepool(|_| {
        may_look()?;
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(process)
            .ok_or(Cannot::OtherApp)?;
        let bundle = app.bundleIdentifier().map(|name| name.to_string());
        let bundle = bundle.ok_or(Cannot::OtherApp)?;
        if u32::try_from(process) == Ok(std::process::id()) || bundle.starts_with(NESSA) {
            return Err(Cannot::OtherApp);
        }
        if ASKS_FOR_MACOS.contains(&bundle.as_str()) {
            return Err(Cannot::Private);
        }
        let mut at = Element::at(process, spot.x, spot.y)?;
        for _ in 0..CLIMB {
            let element = at.ok_or(Cannot::NothingThere)?;
            if role_of(&element)?.is_some() {
                return Ok(Arc::new(AppThing {
                    element,
                    is_settings: SETTINGS.contains(&bundle.as_str()),
                }) as Arc<dyn Thing>);
            }
            at = element.parent()?;
        }
        Err(Cannot::NothingThere)
    })
}

pub(super) fn keys_held() -> bool {
    down() != Modifiers::default()
}

pub(super) fn all_presses() -> u32 {
    presses().wrapping_add(clicks())
}
