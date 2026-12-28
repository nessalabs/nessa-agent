use window_vibrancy::{
    apply_vibrancy, clear_vibrancy, NSVisualEffectMaterial, NSVisualEffectState,
};

const PANEL_RADIUS: f64 = 18.0;

pub fn set(window: &tauri::WebviewWindow, frosted: bool) -> Result<(), String> {
    clear_vibrancy(window).map_err(|error| error.to_string())?;

    if !frosted {
        return window
            .set_background_color(Some(tauri::window::Color(0, 0, 0, 0)))
            .map_err(|error| error.to_string());
    }

    apply_vibrancy(
        window,
        NSVisualEffectMaterial::HudWindow,
        Some(NSVisualEffectState::Active),
        Some(PANEL_RADIUS),
    )
    .map_err(|error| error.to_string())
}
