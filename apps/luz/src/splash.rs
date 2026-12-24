//! The loading banner: Luz's icon beside Ansel Adams' *The Tetons and the Snake River* while the
//! window gets ready. The Nodalia apps share it (`nodalia-splash`).

use luz_ui_egui::state::AppSettings;
use luz_ui_egui::theme::Tokens;
use nodalia_splash::{Colors, Splash};

const BACKDROP: &[u8] = include_bytes!("../../../assets/splash/luz.jpg");
/// Who took the photograph, as the banner prints it.
const CREDIT: &str = "Ansel Adams, 1942";

/// The banner in the saved theme, or `None` when it was switched off. The language is already set.
pub(crate) fn banner(ctx: &egui::Context, settings: Option<&AppSettings>, language: &str) -> Option<Splash> {
    let default = AppSettings::default();
    let settings = settings.unwrap_or(&default);
    if !settings.loading_banner {
        return None;
    }
    let (t, status) = Tokens::for_loading(settings, ctx.system_theme());
    let colors = Colors::new(t.window, t.chrome, t.text, t.text_label, t.accent, t.track);
    let icon = crate::app_icon().picture(256);
    let mut splash = Splash::new("Luz", env!("CARGO_PKG_VERSION"), colors).with_status(status).with_backdrop_jpeg(BACKDROP).with_credit(CREDIT);
    if icon.width > 0 && icon.height > 0 {
        splash = splash.with_icon_rgba(icon.rgba, icon.width, icon.height);
    }
    splash = splash.with_home(crate::prefs::prefs_path().and_then(|p| Some(p.parent()?.to_path_buf())), &["ui.json"], language);
    // Preferences: keep the banner at least this long.
    if let Some(seconds) = settings.loading_banner_stay.parse::<u64>().ok().filter(|s| *s > 0) {
        splash = splash.with_min_visible(std::time::Duration::from_secs(seconds.min(10)));
    }
    Some(splash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_banner_shows_until_it_is_switched_off() {
        let ctx = egui::Context::default();
        assert!(banner(&ctx, None, "en").is_some());
        let off = AppSettings { loading_banner: false, ..AppSettings::default() };
        assert!(banner(&ctx, Some(&off), "en").is_none());
    }
}
