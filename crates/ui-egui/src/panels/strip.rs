//! The tools (Presets, Edit, Crop, Remove, Masking, Red Eye …): a row in the Tools island, or a
//! vertical rail at the far right while that island is closed.

use egui::vec2;
use serde_json::json;

use crate::LuzApp;
use crate::icons::Icon;
use crate::state::RightPanel;
use crate::theme::Tokens;
use crate::widgets::icon_button;

/// Height of one tool button.
const BUTTON_H: f32 = 40.0;
/// Space between tool buttons.
const GAP: f32 = 6.0;
/// Height and least width of a tool button in the Tools island's row.
const ROW_H: f32 = 34.0;
const MIN_ROW_BUTTON: f32 = 26.0;
/// A shorter window keeps the rail: the row would push the panel's own contents out of sight.
const ROW_MIN_WINDOW_H: f32 = 560.0;

fn row_fits(ctx: &egui::Context) -> bool {
    ctx.content_rect().height() >= ROW_MIN_WINDOW_H
}

/// The `panel.*` tools in the order both the rail and the row list them. `RightPanel::None`
/// stands for Presets, which is a panel of its own on the other side.
type Tool = (&'static str, Icon, RightPanel, &'static str);
const TOOLS: [Tool; 10] = [
    ("presets", Icon::Presets, RightPanel::None, "Presets (Shift+P)"),
    ("edit", Icon::Sliders, RightPanel::Edit, "Edit (E)"),
    ("crop", Icon::Crop, RightPanel::Crop, "Crop & Rotate (C)"),
    ("remove", Icon::Eraser, RightPanel::Remove, "Remove (H)"),
    ("masking", Icon::Mask, RightPanel::Masking, "Masking (M)"),
    ("redeye", Icon::Eye, RightPanel::RedEye, "Red Eye"),
    ("versions", Icon::Versions, RightPanel::Versions, "Versions (Shift+V)"),
    ("activity", Icon::Activity, RightPanel::Activity, "History & Activity (Y)"),
    ("keywords", Icon::Tag, RightPanel::Keywords, "Keywords (K)"),
    ("info", Icon::Info, RightPanel::Info, "Info (I)"),
];

/// The tools as a row at the top of the Tools island, in two rows when it is narrow. The rail
/// at the window's edge only stands in while that panel is closed.
pub fn row(app: &mut LuzApp, ui: &mut egui::Ui) {
    if !row_fits(ui.ctx()) {
        return;
    }
    ui.scope(|ui| {
        crate::widgets::announce_region(ui, egui::accesskit::Role::Toolbar, crate::i18n::tr("Tool strip"));
        row_contents(app, ui);
    });
}

fn row_contents(app: &mut LuzApp, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    let has_photo = app.session.active().is_some();
    let pad = 8.0;
    let width = (ui.available_width() - 2.0 * pad).max(0.0);
    let per_row = if width >= TOOLS.len() as f32 * MIN_ROW_BUTTON { TOOLS.len() } else { TOOLS.len().div_ceil(2) };
    let size = vec2((width / per_row as f32).floor().clamp(0.0, BUTTON_H), ROW_H);
    ui.add_space(pad / 2.0);
    for tools in TOOLS.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(pad + ((width - size.x * per_row as f32) / 2.0).max(0.0));
            for &tool in tools {
                button(app, ui, tool, size, has_photo);
            }
        });
    }
    ui.add_space(pad / 2.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(line, 0.0, t.divider);
}

/// One tool button, lit while its panel is the one shown.
fn button(app: &mut LuzApp, ui: &mut egui::Ui, (id, icon, panel, tip): Tool, size: egui::Vec2, has_photo: bool) {
    let on = match panel {
        RightPanel::None => app.ui.presets,
        RightPanel::Edit => matches!(app.ui.right, RightPanel::Edit | RightPanel::Profiles),
        panel => app.ui.right == panel,
    };
    let enabled = has_photo || panel == RightPanel::Activity;
    if icon_button(ui, id, icon, size, on, enabled, tip).clicked() {
        let _ = app.run(&format!("panel.{id}"), json!({}));
    }
}

pub fn show(app: &mut LuzApp, ui: &mut egui::Ui) {
    if row_fits(ui.ctx()) && crate::docking::exposed(app, crate::docking::Panel::Tools) && app.ui.right != RightPanel::None {
        return;
    }
    let t = Tokens::get(ui.ctx());
    // an island of its own on the window colour, a gap from the panels on its left and from the
    // window's right and bottom edges
    let gap = crate::theme::ISLAND_GAP;
    let pad = 8.0;
    egui::Panel::right("tool_strip")
        .exact_size(t.strip_w + 2.0 * gap)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(t.window).inner_margin(egui::Margin {
            left: gap as i8,
            right: gap as i8,
            top: pad as i8,
            bottom: (gap + pad) as i8,
        }))
        .show(ui, |ui| {
            let island = ui.max_rect().expand2(egui::vec2(0.0, pad));
            ui.painter().rect_filled(island, crate::theme::ISLAND_RADIUS, t.chrome);
            crate::widgets::announce_region(ui, egui::accesskit::Role::Toolbar, crate::i18n::tr("Tool strip"));
            let has_photo = app.session.active().is_some();
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = GAP;
                let sz = vec2(t.strip_w, BUTTON_H);
                for &tool in &TOOLS[..8] {
                    button(app, ui, tool, sz, has_photo);
                    if matches!(tool.0, "edit" | "redeye") {
                        separator(ui, &t);
                    }
                }
                if icon_button(ui, "more", Icon::More, sz, false, true, "More").clicked() {
                    app.ui.dialog = Some(crate::state::Dialog::About);
                }
            });
            // bottom icons: two buttons and one gap tall, so Info ends at the bottom margin as
            // Presets starts at the top one
            let bottom = ui.max_rect().bottom();
            let mut child =
                ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(
                    egui::pos2(ui.max_rect().left(), bottom - (2.0 * BUTTON_H + GAP)),
                    ui.max_rect().right_bottom(),
                )));
            child.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = GAP;
                let sz = vec2(t.strip_w, BUTTON_H);
                for &tool in &TOOLS[8..] {
                    button(app, ui, tool, sz, has_photo);
                }
            });
        });
}

fn separator(ui: &mut egui::Ui, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(vec2(t.strip_w - 16.0, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, t.button_border.gamma_multiply(0.7));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use crate::headless::HeadlessView;

    #[test]
    fn info_ends_as_far_above_the_bottom_as_presets_starts_below_the_top() {
        let mut app = LuzApp::new(luz_engine::Session::new(), Services::default());
        app.ui.right = RightPanel::None;
        let mut view = HeadlessView::new();
        let mut widgets = vec![];
        for frame in 0..3 {
            let raw = HeadlessView::raw_input(vec2(300.0, 700.0), 1.0, frame as f64 / 60.0, vec![]);
            view.run(raw, |ui| show(&mut app, ui));
            widgets = crate::widgets::take_registry(&view.ctx);
        }
        let rect = |id: &str| widgets.iter().find(|(w, _)| w == id).unwrap_or_else(|| panic!("{id} not registered")).1;
        let (presets, keywords, info) = (rect("icon:presets"), rect("icon:keywords"), rect("icon:info"));
        // the island stops the window's gap short of the bottom edge
        let (top, bottom) = (presets.top(), 700.0 - crate::theme::ISLAND_GAP - info.bottom());
        assert!((top - bottom).abs() < 0.5, "Presets starts {top} below the top, Info ends {bottom} above the bottom");
        assert_eq!(info.top() - keywords.bottom(), GAP, "the bottom buttons are spaced like the top ones");
    }
}
