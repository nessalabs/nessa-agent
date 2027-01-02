use tauri::{
    image::Image,
    menu::{CheckMenuItem, CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, Wry,
};

use serde::Serialize;
use std::io;
use std::sync::Arc;

use crate::app_link::{ToNessa, TrayRect};
use crate::composition::ShellDeps;
use crate::host;
use crate::panel;
use crate::roles;
use crate::settings::SettingsStore;

pub struct SurfaceMenuItem(pub CheckMenuItem<Wry>);

pub struct Present(pub bool);
struct QuitPolicyMenuItem(CheckMenuItem<Wry>);

const TRAY_ID: &str = "nessa-tray";
#[cfg(debug_assertions)]
const SHOW_SETUP_ITEM: &str = "show-setup";
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray-icon.png");

fn toggle_quit_policy(settings: &dyn SettingsStore) -> io::Result<bool> {
    settings
        .update(&mut |chosen| chosen.stop_agents_on_quit = !chosen.stop_agents_on_quit)
        .map(|written| written.stop_agents_on_quit)
}

pub fn create(app: &AppHandle, deps: &ShellDeps) -> tauri::Result<()> {
    let open_window = MenuItemBuilder::with_id("open-window", "Open Nessa").build(app)?;
    let toggle = MenuItemBuilder::with_id("toggle", "Show Panel").build(app)?;
    let transparent = CheckMenuItemBuilder::with_id("surface", "Transparent")
        .checked(false)
        .build(app)?;
    let stop_agents =
        CheckMenuItemBuilder::with_id("stop-agents-on-quit", "Stop active agents when quitting")
            .checked(deps.settings.load().stop_agents_on_quit)
            .build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit Nessa Panel").build(app)?;
    let menu = MenuBuilder::new(app).items(&[&open_window, &toggle, &transparent]);
    #[cfg(debug_assertions)]
    let menu = menu.separator().text(SHOW_SETUP_ITEM, "Show setup again");
    let menu = menu.separator().items(&[&stop_agents, &quit]).build()?;

    app.manage(SurfaceMenuItem(transparent));
    app.manage(QuitPolicyMenuItem(stop_agents));

    let deps = deps.clone();
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open-window" => roles::open_nessa(app),
            "toggle" => {
                panel::toggle(app);
            }
            "surface" => {
                let _ = app.emit(host::TOGGLE_SURFACE, ());
            }
            "stop-agents-on-quit" => match toggle_quit_policy(&*deps.settings) {
                Ok(stop_agents) => {
                    if let Some(item) = app.try_state::<QuitPolicyMenuItem>() {
                        let _ = item.0.set_checked(stop_agents);
                    }
                }
                Err(error) => crate::host_log::warn(format!("could not save settings: {error}")),
            },
            #[cfg(debug_assertions)]
            SHOW_SETUP_ITEM => roles::tell_nessa(app, ToNessa::RestartSetup),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                panel::toggle(tray.app_handle());
            }
        });

    match Image::from_bytes(TRAY_ICON) {
        Ok(icon) => builder = builder.icon(icon),
        Err(error) => {
            crate::host_log::warn(format!("falling back to the app icon in the tray: {error}"));
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
        }
    }

    builder.build(app)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct TrayPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrayLayout {
    pub centre: (f64, f64),
    pub origin: (f64, f64),
    pub scale: f64,
}

pub trait TrayGeometry: Send + Sync {
    fn layout(&self, tray: TrayRect) -> Result<Option<TrayLayout>, String>;
}

struct NativeTrayGeometry(AppHandle);

impl TrayGeometry for NativeTrayGeometry {
    fn layout(&self, tray: TrayRect) -> Result<Option<TrayLayout>, String> {
        let Some(window) = self.0.get_webview_window(panel::SETUP_WINDOW) else {
            return Ok(None);
        };
        let scale = window.scale_factor().map_err(|error| error.to_string())?;
        let origin = window.inner_position().map_err(|error| error.to_string())?;
        Ok(Some(TrayLayout {
            centre: (tray.x + tray.width / 2.0, tray.y + tray.height / 2.0),
            origin: (f64::from(origin.x), f64::from(origin.y)),
            scale,
        }))
    }
}

pub fn tray_geometry(app: &AppHandle) -> Arc<dyn TrayGeometry> {
    Arc::new(NativeTrayGeometry(app.clone()))
}

pub fn tray_rect(app: &AppHandle) -> Option<TrayRect> {
    let tray = app.tray_by_id(TRAY_ID)?;
    let rect = match tray.rect() {
        Ok(rect) => rect?,
        Err(error) => {
            tracing::warn!(target: "nessa.setup", %error, "could not read where the tray icon is");
            return None;
        }
    };
    let scale = app
        .get_webview_window(panel::MAIN_WINDOW)
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    let position = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    Some(TrayRect {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

#[tauri::command]
pub async fn setup_tray_point(
    window: tauri::WebviewWindow,
    app: AppHandle,
    deps: State<'_, ShellDeps>,
) -> Result<Option<TrayPoint>, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::SETUP_ONLY)?;
    let tray = crate::roles::panel_tray_rect(&app).await;
    Ok(aim(deps.tray_geometry.as_ref(), tray))
}

fn aim(geometry: &dyn TrayGeometry, tray: Option<TrayRect>) -> Option<TrayPoint> {
    match geometry.layout(tray?) {
        Ok(layout) => {
            layout.and_then(|layout| tray_point(layout.centre, layout.origin, layout.scale))
        }
        Err(error) => {
            tracing::warn!(target: "nessa.setup", %error, "could not read where the tray icon is");
            None
        }
    }
}

fn tray_point(centre: (f64, f64), origin: (f64, f64), scale: f64) -> Option<TrayPoint> {
    let finite = [centre.0, centre.1, origin.0, origin.1, scale]
        .iter()
        .all(|value| value.is_finite());
    if !finite || scale <= 0.0 {
        return None;
    }
    Some(TrayPoint {
        x: (centre.0 - origin.0) / scale,
        y: (centre.1 - origin.1) / scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_point_is_measured_from_the_page_in_css_pixels() {
        assert_eq!(
            tray_point((2800.0, 22.0), (0.0, 0.0), 2.0),
            Some(TrayPoint { x: 1400.0, y: 11.0 })
        );
        assert_eq!(
            tray_point((1300.0, 12.0), (100.0, -20.0), 1.0),
            Some(TrayPoint { x: 1200.0, y: 32.0 })
        );
    }

    #[test]
    fn no_tray_point_is_made_up_from_a_broken_scale() {
        assert_eq!(tray_point((10.0, 10.0), (0.0, 0.0), 0.0), None);
        assert_eq!(tray_point((f64::NAN, 10.0), (0.0, 0.0), 1.0), None);
    }

    struct Answers(Result<Option<TrayLayout>, String>);

    impl TrayGeometry for Answers {
        fn layout(&self, _tray: TrayRect) -> Result<Option<TrayLayout>, String> {
            self.0.clone()
        }
    }

    const ICON: Option<TrayRect> = Some(TrayRect {
        x: 2788.0,
        y: 10.0,
        width: 24.0,
        height: 24.0,
    });

    #[test]
    fn the_command_aims_at_what_the_window_server_reports() {
        let reported = Answers(Ok(Some(TrayLayout {
            centre: (2800.0, 22.0),
            origin: (0.0, 0.0),
            scale: 2.0,
        })));
        assert_eq!(aim(&reported, ICON), Some(TrayPoint { x: 1400.0, y: 11.0 }));
    }

    #[test]
    fn an_absent_tray_or_window_gives_no_point() {
        assert_eq!(aim(&Answers(Ok(None)), ICON), None);
    }

    #[test]
    fn no_tray_from_the_panel_gives_no_point() {
        let reported = Answers(Ok(Some(TrayLayout {
            centre: (2800.0, 22.0),
            origin: (0.0, 0.0),
            scale: 2.0,
        })));
        assert_eq!(aim(&reported, None), None);
    }

    #[test]
    fn a_refused_read_gives_no_point() {
        assert_eq!(aim(&Answers(Err("no window server".into())), ICON), None);
    }

    #[test]
    fn a_malformed_layout_gives_no_point() {
        for layout in [
            TrayLayout {
                centre: (10.0, 10.0),
                origin: (0.0, 0.0),
                scale: -1.0,
            },
            TrayLayout {
                centre: (10.0, f64::INFINITY),
                origin: (0.0, 0.0),
                scale: 1.0,
            },
            TrayLayout {
                centre: (10.0, 10.0),
                origin: (f64::NAN, 0.0),
                scale: 1.0,
            },
        ] {
            assert_eq!(aim(&Answers(Ok(Some(layout))), ICON), None);
        }
    }
    use crate::settings::testing::in_memory;

    #[test]
    fn the_quit_policy_toggle_reports_the_value_it_wrote() {
        let settings = in_memory();

        assert!(toggle_quit_policy(&settings.store).expect("an absent file takes the change"));
        assert!(settings.store.load().stop_agents_on_quit);

        assert!(!toggle_quit_policy(&settings.store).expect("a readable file takes the change"));
        assert!(!settings.store.load().stop_agents_on_quit);
    }

    #[test]
    fn the_toggle_flips_what_the_file_says_rather_than_what_the_menu_shows() {
        let settings = in_memory();
        settings
            .storage
            .put(&settings.path, br#"{"stopAgentsOnQuit":true}"#);

        assert!(!toggle_quit_policy(&settings.store).expect("a readable file takes the change"));
    }

    #[test]
    fn a_malformed_settings_file_is_refused_and_its_bytes_are_left_alone() {
        let settings = in_memory();
        let original = br#"{ "stopAgentsOnQuit": true, "#.to_vec();
        settings.storage.put(&settings.path, &original);

        let refused = toggle_quit_policy(&settings.store)
            .expect_err("defaults are not a basis for replacing a file that failed to parse");

        assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
        assert_eq!(settings.storage.get(&settings.path), Some(original));
    }

    #[test]
    fn the_toggle_keeps_the_keys_it_did_not_change() {
        let settings = in_memory();
        settings.storage.put(
            &settings.path,
            br#"{"panel":{"width":640,"minWidth":500},"onboarding":{"completed":true}}"#,
        );

        assert!(toggle_quit_policy(&settings.store).expect("a readable file takes the change"));

        let saved = settings.store.load();
        assert!(saved.stop_agents_on_quit);
        assert_eq!(saved.panel.width, 640.0);
        assert_eq!(saved.panel.min_width, 500.0);
        assert!(saved.onboarding.completed);
    }
}
