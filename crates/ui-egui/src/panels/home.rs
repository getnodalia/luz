//! The Home screen: "What shall we develop?" with the ways to start.

use egui::{Align2, CornerRadius, Rect, Sense, Ui, pos2, vec2};
use serde_json::json;

use crate::LuzApp;
use crate::icons::{Icon, paint};
use crate::theme::Tokens;

const WIDTH: f32 = 1000.0;
const CARD_H: f32 = 78.0;
const GAP: f32 = 12.0;

/// Draw Home in the central area: the question and a card per way to start.
pub fn show(app: &mut LuzApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    crate::widgets::announce_region(ui, egui::accesskit::Role::Main, crate::i18n::tr("Home Screen"));
    let area = ui.max_rect();
    let width = (area.width() - 48.0).clamp(1.0, WIDTH);
    let left = area.center().x - width / 2.0;
    let top = area.top() + (area.height() * 0.08).clamp(16.0, 72.0);
    let title = ui.painter().text(pos2(left, top), Align2::LEFT_TOP, crate::i18n::tr("What shall we develop?"), t.semibold(30.0), t.text);
    let columns = if width >= 700.0 { 3.0 } else { 1.0 };
    let card_w = (width - (columns - 1.0) * GAP) / columns;
    let cards = [
        ("home:import", Icon::Plus, "Import Photos…", "From a folder, a card or a camera", "file.addPhotos"),
        ("home:library", Icon::Photos, "Open the library", "All your photos, by date", "view.library"),
        ("home:other", Icon::Folder, "Open Library…", "Work in another library folder", "app.openLibrary"),
    ];
    let mut at = pos2(left, title.bottom() + 28.0);
    let mut chosen = None;
    for (id, icon, name, sub, cmd) in cards {
        if at.x + card_w > left + width + 0.5 {
            at = pos2(left, at.y + CARD_H + GAP);
        }
        if card(ui, &t, Rect::from_min_size(at, vec2(card_w, CARD_H)), id, icon, crate::i18n::tr(name), crate::i18n::tr(sub)) {
            chosen = Some(cmd);
        }
        at.x += card_w + GAP;
    }
    if let Some(cmd) = chosen
        && let Err(e) = app.run(cmd, json!({}))
    {
        app.toast_error(ui.ctx(), e);
    }
}

/// A way to start: a round icon, a name and a line under it on an island; true when chosen.
fn card(ui: &mut Ui, t: &Tokens, r: Rect, id: &str, icon: Icon, name: &str, sub: &str) -> bool {
    let resp = ui.interact(r, egui::Id::unique(id), Sense::click());
    crate::widgets::announce(&resp, name);
    crate::widgets::register(ui, id, r);
    ui.painter().rect_filled(r, CornerRadius::same(16), if resp.hovered() || resp.has_focus() { t.hover } else { t.chrome });
    let disc = Rect::from_center_size(pos2(r.min.x + 39.0, r.center().y), vec2(42.0, 42.0));
    ui.painter().rect_filled(disc, CornerRadius::same(21), t.field);
    paint(ui.painter(), disc.shrink(11.0), icon, t.accent);
    let room = (r.width() - 86.0).max(0.0);
    let line = |text: &str, font: egui::FontId| {
        crate::widgets::elide_head(text, room, |s| ui.painter().layout_no_wrap(s.to_string(), font.clone(), t.text).size().x)
    };
    let (name_shown, sub_shown) = (line(name, t.semibold(14.0)), line(sub, t.font(12.0)));
    ui.painter().text(pos2(r.min.x + 74.0, r.center().y - 9.0), Align2::LEFT_CENTER, name_shown, t.semibold(14.0), t.text);
    ui.painter().text(pos2(r.min.x + 74.0, r.center().y + 10.0), Align2::LEFT_CENTER, sub_shown, t.font(12.0), t.text_dim);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
