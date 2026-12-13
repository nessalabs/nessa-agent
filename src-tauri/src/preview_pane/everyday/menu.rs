//! Which lines a context target offers.
//!
//! The host turns the lines into a native menu. A link or an image that is
//! not an `http` or `https` page is omitted.

use nessa_browser_contracts::everyday::SitePrompt;
use nessa_browser_contracts::page::PageUrl;

/// What the pointer was on, plus what the tab can do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) struct MenuTarget {
    pub can_back: bool,
    pub can_forward: bool,
    pub can_reload: bool,
    pub link: Option<PageUrl>,
    pub image: Option<PageUrl>,
    pub page: Option<PageUrl>,
}

/// One line, in menu order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) struct MenuLine {
    pub id: &'static str,
    pub label: &'static str,
    pub enabled: bool,
    pub command: MenuCommand,
}

/// What choosing the line does. The host fills in the tab.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) enum MenuCommand {
    Back,
    Forward,
    Reload,
    Copy(String),
    OpenTab(String),
    OpenExternal(String),
    SaveImage(String),
}

/// A chosen line, remembered until the menu is replaced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) struct Armed {
    pub key: String,
    pub command: MenuCommand,
}

pub(in crate::preview_pane) fn menu_lines(target: &MenuTarget) -> Vec<MenuLine> {
    let mut lines = vec![
        MenuLine {
            id: "back",
            label: "Back",
            enabled: target.can_back,
            command: MenuCommand::Back,
        },
        MenuLine {
            id: "forward",
            label: "Forward",
            enabled: target.can_forward,
            command: MenuCommand::Forward,
        },
        MenuLine {
            id: "reload",
            label: "Reload",
            enabled: target.can_reload,
            command: MenuCommand::Reload,
        },
    ];
    if let Some(link) = &target.link {
        let url = link.as_str().to_owned();
        lines.push(MenuLine {
            id: "copy-link",
            label: "Copy link address",
            enabled: true,
            command: MenuCommand::Copy(url.clone()),
        });
        lines.push(MenuLine {
            id: "open-tab",
            label: "Open link in new tab",
            enabled: true,
            command: MenuCommand::OpenTab(url.clone()),
        });
        lines.push(MenuLine {
            id: "open-external",
            label: "Open in default browser",
            enabled: true,
            command: MenuCommand::OpenExternal(url),
        });
    } else if let Some(page) = &target.page {
        lines.push(MenuLine {
            id: "open-external",
            label: "Open in default browser",
            enabled: true,
            command: MenuCommand::OpenExternal(page.as_str().to_owned()),
        });
    }
    if let Some(image) = &target.image {
        let url = image.as_str().to_owned();
        lines.push(MenuLine {
            id: "copy-image",
            label: "Copy image address",
            enabled: true,
            command: MenuCommand::Copy(url.clone()),
        });
        lines.push(MenuLine {
            id: "save-image",
            label: "Save image",
            enabled: true,
            command: MenuCommand::SaveImage(url),
        });
    }
    lines
}

pub(in crate::preview_pane) fn prompt_label(prompt: SitePrompt) -> &'static str {
    match prompt {
        SitePrompt::Camera => "camera",
        SitePrompt::Microphone => "microphone",
        SitePrompt::Location => "location",
        SitePrompt::Notifications => "notifications",
        SitePrompt::Clipboard => "clipboard",
    }
}
