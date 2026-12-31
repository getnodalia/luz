//! The top bar: the main menu, Home and the sidebar toggle, the title, the Library/Develop
//! capsule, search, filter, the action icons and Export.

use egui::{Align2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use crate::LuzApp;
use crate::icons::{Icon, paint};
use crate::state::ViewMode;
use crate::theme::Tokens;
use crate::widgets::{icon_button, register};

/// The bar doubles as the window's title bar: dragging its empty space moves the window and a
/// double-click acts as the system setting says. Made before the bar's widgets so they win the click.
fn window_handle(ui: &mut egui::Ui, bar: Rect) {
    register(ui, "region:titlebar", bar);
    let resp = nodalia_window::title_bar::empty_area(ui, bar);
    crate::widgets::announce(&resp, crate::i18n::tr("Title bar"));
}

/// Draw the top bar: the titlebar drag area, the main menu, Home, the sidebar toggle and the
/// title, the centred Library/Develop capsule, the search field, the filter button with its
/// active count, the action icons and Export.
pub fn show(app: &mut LuzApp, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    // room for the traffic lights; in full screen they are gone, and the main menu sits as far
    // from the left edge as Export from the right (12 margin + 4)
    let left = match (app.integrated_titlebar, app.window_is_fullscreen) {
        (true, false) => 78,
        (true, true) => 16,
        (false, _) => 10,
    };
    // A dialog fades the disabled bar's controls, and its fill with them. A sheet leaves the title bar's
    // color alone (the window buttons the OS draws over it stay lit), so the fill is painted unfaded
    // beneath, in a slot reserved before the bar's own shapes.
    let sheet = app.integrated_titlebar && !app.window_is_fullscreen && app.ui.dialog.is_some();
    let slot = sheet.then(|| ui.ctx().layer_painter(ui.layer_id()).add(egui::Shape::Noop));
    let fill = if sheet { egui::Color32::TRANSPARENT } else { t.window };
    let panel = egui::Panel::top("top_bar")
        .exact_size(t.top_bar_h)
        .frame(egui::Frame::NONE.fill(fill).inner_margin(egui::Margin { left, right: 12, top: 0, bottom: 0 }))
        .show(ui, |ui| {
            crate::widgets::announce_region(ui, egui::accesskit::Role::Toolbar, crate::i18n::tr("Top bar"));
            let full = ui.max_rect();
            // The whole bar, its margins included. The search field is centred on this and not on
            // `full`, which is only what the margins leave: on macOS the left margin holds the
            // traffic lights' room, and full screen gives that room back. Centring on `full` moved
            // the field, and changed its width, every time that room changed (issue #2365).
            let bar = Rect::from_min_max(pos2(full.left() - left as f32, full.top()), pos2(full.right() + 12.0, full.bottom()));
            if app.integrated_titlebar {
                window_handle(ui, bar);
            } else if app.custom_titlebar {
                register(ui, "region:titlebar", bar);
                crate::titlebar::drag_area(ui, bar);
            }
            // Nodalia's window controls take the bar's right end on Linux
            let controls = if app.custom_titlebar { crate::titlebar::WIDTH } else { 0.0 };
            if app.custom_titlebar {
                crate::titlebar::window_controls(ui, &t, bar);
            }
            let start = nav_buttons(app, ui, &t, full);
            let end = right_icons(app, ui, &t, Rect::from_min_max(full.min, pos2(full.right() - controls, full.bottom())));
            let tabs = mode_tabs(app, ui, &t, bar, start, end);
            title(app, ui, &t, start, tabs.left());
        });
    if let Some(slot) = slot {
        ui.ctx().layer_painter(ui.layer_id()).set(slot, egui::Shape::rect_filled(panel.response.rect, 0.0, t.window));
    }
}

/// The main menu, Home and the sidebar toggle at the bar's left; returns where they end.
fn nav_buttons(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, full: Rect) -> f32 {
    app_menu(app, ui, t, full, full.left() + 14.0);
    let at = |x: f32| Rect::from_center_size(pos2(x, full.center().y), vec2(30.0, 30.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at(full.left() + 54.0)));
    if icon_button(&mut child, "home", Icon::Home, vec2(30.0, 30.0), app.ui.home, true, crate::i18n::tr("Home Screen")).clicked() {
        let _ = app.run("view.home", json!({}));
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at(full.left() + 90.0)));
    if icon_button(&mut child, "sidebar", Icon::Sidebar, vec2(30.0, 30.0), app.ui.left_panel, true, crate::i18n::tr("Show/hide My Photos panel"))
        .clicked()
    {
        let _ = app.run("view.leftPanel", json!({}));
    }
    full.left() + 114.0
}

/// What is on screen, between `left` and `right`: the photo's name, or the source's title and count.
fn title(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, left: f32, right: f32) {
    let room = right - left - 24.0;
    if app.ui.home || room < 40.0 {
        return;
    }
    let text = match app.ui.view {
        ViewMode::Detail => app.session.active().and_then(|id| app.session.catalog.photo(id)).map(|p| p.file_name.clone()),
        _ => Some(crate::i18n::source_title(&app.session)),
    };
    let Some(text) = text else { return };
    let font = t.semibold(14.0);
    let shown = crate::widgets::elide_head(&text, room, |s| ui.painter().layout_no_wrap(s.to_string(), font.clone(), t.text).size().x);
    let y = ui.max_rect().center().y;
    ui.painter().text(pos2(left + 12.0, y), Align2::LEFT_CENTER, shown, font, t.text);
}

/// The Library and Develop capsule, centred on the window and kept between `left` and `right`.
fn mode_tabs(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, bar: Rect, left: f32, right: f32) -> Rect {
    let developing = app.ui.view == ViewMode::Detail;
    let modes = [("mode:library", crate::i18n::tr("Library"), !developing), ("mode:develop", crate::i18n::tr("Develop"), developing)];
    let font = t.semibold(12.5);
    let text: f32 = modes.iter().map(|(_, n, _)| ui.painter().layout_no_wrap((*n).to_string(), font.clone(), t.text).size().x).sum();
    let pad = ((right - left - text - 24.0) / 4.0).clamp(4.0, 18.0);
    let total = text + 4.0 * pad + 10.0;
    let x = (bar.center().x - total / 2.0).min(right - 8.0 - total).max(left + 8.0);
    let y = ui.max_rect().center().y;
    let capsule = Rect::from_min_size(pos2(x, y - 17.0), vec2(total, 34.0));
    ui.painter().rect_filled(capsule, 17.0, t.chrome);
    let mut at = x + 4.0;
    let mut picked = None;
    for (id, name, current) in modes {
        let selected = current && !app.ui.home;
        let ink = if selected { t.window } else { t.text_label };
        let galley = ui.painter().layout_no_wrap(name.to_string(), font.clone(), ink);
        let r = Rect::from_min_size(pos2(at, y - 13.0), vec2(galley.size().x + 2.0 * pad, 26.0));
        at = r.right() + 2.0;
        let resp = ui.interact(r, egui::Id::unique(id), Sense::click());
        crate::widgets::announce(&resp, name);
        register(ui, id, r);
        if selected {
            ui.painter().rect_filled(r, 13.0, t.text);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 13.0, t.hover);
        }
        ui.painter().galley(r.center() - galley.size() / 2.0, galley, ink);
        if resp.clicked() {
            picked = Some(id);
        }
    }
    if let Some(id) = picked {
        let cmd = if id == "mode:library" { "view.library" } else { "view.develop" };
        if let Err(e) = app.run(cmd, json!({})) {
            app.toast_error(ui.ctx(), e);
        }
    }
    capsule
}

/// The centred search field with its placeholder and focus ring.
fn search_field(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, sr: Rect) {
    // search field (centred on the window)
    let id = crate::text_field::id("field:search");
    if std::mem::take(&mut app.ui.focus_search) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect(
        sr,
        4.0,
        if focused { t.canvas } else { t.field },
        if focused { Stroke::new(1.0, t.accent) } else { Stroke::NONE },
        StrokeKind::Inside,
    );
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(sr.shrink2(vec2(10.0, 4.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let empty = app.ui.search.is_empty();
    if empty && !focused {
        let g = child.painter().layout_no_wrap(crate::i18n::tr("Search Photos").into(), t.font(13.5), t.text_dim);
        let w = g.size().x + 24.0;
        let x0 = sr.center().x - w / 2.0;
        paint(child.painter(), Rect::from_min_size(pos2(x0, sr.center().y - 8.0), vec2(16.0, 16.0)), Icon::Search, t.text_dim);
        child.painter().galley(pos2(x0 + 24.0, sr.center().y - g.size().y / 2.0), g, t.text_dim);
    }
    let resp = crate::text_field::TextField::singleline("field:search", &mut app.ui.search)
        .label(crate::i18n::tr("Search Photos"))
        .frame(false)
        .width(sr.width() - 20.0)
        .font(t.font(13.5))
        .text_color(t.text)
        .show(&mut child)
        .response;
    if resp.changed() {
        let q = app.ui.search.clone();
        let _ = app.run("library.filter", json!({"text": q}));
    }
}

/// The filter icon beside the search field, with the active-filter badge.
fn filter_button(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, sr: Rect) {
    // filter icon right of the search field
    let fr = Rect::from_center_size(pos2(sr.right() + 22.0, sr.center().y), vec2(28.0, 28.0));
    let fresp = ui.interact(fr, egui::Id::unique("filter-btn"), Sense::click());
    crate::widgets::announce(&fresp, crate::i18n::tr("Filters"));
    register(ui, "icon:filter", fr);
    let filtering = app.session.filter != Default::default() || app.ui.filter_bar;
    paint(
        ui.painter(),
        fr.shrink(6.0),
        Icon::Filter,
        if filtering {
            t.accent
        } else if fresp.hovered() {
            t.text
        } else {
            t.icon
        },
    );
    // badge: how many filters are on, even with the filter bar closed
    let active = luz_engine::filter_chips(&app.session.filter, &app.session.catalog).len();
    if active > 0 {
        let c = fr.right_top() + vec2(-3.0, 8.0);
        ui.painter().circle_filled(c, 7.0, t.accent);
        ui.painter().text(c, Align2::CENTER_CENTER, active.to_string(), t.semibold(9.5), t.canvas);
    }
    let fresp = fresp.on_hover_text(if active > 0 {
        crate::i18n::tr_format!("Filter bar — {active} active filter{}", if active == 1 { "" } else { "s" }, active = active)
    } else {
        crate::i18n::tr("Filter bar").into()
    });
    if fresp.clicked() {
        let _ = app.run("view.filterBar", json!({}));
    }
}

/// The right side of the bar, from `full`'s right end leftwards: Export, the assistant, the
/// action icons, the filter and the search field; returns where it starts.
fn right_icons(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, full: Rect) -> f32 {
    let mut x = export_button(app, ui, t, full) - 22.0;
    #[cfg(not(target_arch = "wasm32"))]
    if app.assistant_offered() {
        assistant_icon(app, ui, pos2(x, full.center().y));
        x -= 36.0;
    }
    // saving is failing: a warning shows until a save succeeds (nothing is shown otherwise)
    let unsaved = app.session.unsaved().map(|(n, e)| unsaved_tip(n, e));
    let cloud_tip = unsaved.as_deref().unwrap_or_default();
    // Import Photos… beside Export, always one click away, with the key it is bound to now
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let import_tip = match crate::shortcuts::shortcut_of(&app.ui.settings.keymap, "file.addPhotos") {
        Some(sc) => format!("{} ({})", crate::i18n::tr("Import Photos…"), crate::menubar::shortcut_text(sc, mac)),
        None => crate::i18n::tr("Import Photos…").to_string(),
    };
    for (id, icon, tip, cmd) in [
        ("cloud", Icon::Cloud, cloud_tip, ""),
        ("import", Icon::Plus, import_tip.as_str(), "file.addPhotos"),
        ("bell", Icon::Bell, "Activity", "panel.activity"),
    ] {
        let warn = id == "cloud" && unsaved.is_some();
        if id == "cloud" && !warn {
            continue;
        }
        let r = Rect::from_center_size(pos2(x, full.center().y), vec2(28.0, 28.0));
        let tip = crate::i18n::tr(tip);
        let resp = ui.interact(r, egui::Id::unique(("top", id)), Sense::click());
        let name = crate::widgets::accessible_label(&resp, tip);
        let resp = resp.on_hover_text(tip);
        crate::widgets::announce(&resp, name);
        register(ui, format!("icon:{id}"), r);
        let colour = if warn {
            t.caution
        } else if resp.hovered() {
            t.text
        } else {
            t.icon
        };
        paint(ui.painter(), r.shrink(5.0), icon, colour);
        if warn {
            let c = r.right_top() + vec2(-5.0, 6.0);
            ui.painter().circle_filled(c, 6.0, t.reject);
            ui.painter().text(c, Align2::CENTER_CENTER, "!", t.semibold(9.5), t.canvas);
            register(ui, "indicator:unsaved", r);
        }
        // a refusal says why (Import while a Lightroom catalog is coming in)
        if resp.clicked()
            && !cmd.is_empty()
            && let Err(e) = app.run(cmd, json!({}))
        {
            app.toast_error(ui.ctx(), e);
        }
        x -= 36.0;
    }
    // the search field takes what is left, up to 220, with the filter button after it
    let filter_x = x - 2.0;
    let width = (filter_x - full.left() - 520.0).clamp(120.0, 220.0);
    let search = Rect::from_min_size(pos2(filter_x - 20.0 - width, full.center().y - 14.0), vec2(width, 28.0));
    search_field(app, ui, t, search);
    filter_button(app, ui, t, search);
    search.left()
}

/// The filled Export button at the bar's right end; returns its left edge.
fn export_button(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, full: Rect) -> f32 {
    let name = crate::i18n::tr("Export");
    let ink = if t.dark() { t.window } else { egui::Color32::WHITE };
    let galley = ui.painter().layout_no_wrap(name.to_string(), t.semibold(12.5), ink);
    let w = galley.size().x + 32.0;
    let r = Rect::from_min_size(pos2(full.right() - w - 4.0, full.center().y - 15.0), vec2(w, 30.0));
    let resp = ui.interact(r, egui::Id::unique(("top", "share")), Sense::click());
    crate::widgets::announce(&resp, name);
    register(ui, "icon:share", r);
    let fill = if resp.hovered() { t.accent.gamma_multiply(0.85) } else { t.accent };
    ui.painter().rect_filled(r, 15.0, fill);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, ink);
    if resp.clicked()
        && let Err(e) = app.run("dialog.export", json!({}))
    {
        app.toast_error(ui.ctx(), e);
    }
    r.left()
}

/// The assistant's button, left of the other icons.
#[cfg(not(target_arch = "wasm32"))]
fn assistant_icon(app: &mut LuzApp, ui: &mut egui::Ui, at: egui::Pos2) {
    if !app.assistant_offered() {
        return;
    }
    let r = Rect::from_center_size(at, vec2(28.0, 28.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    app.assistant_button(&mut child, 28.0);
}

/// The app menu at `x`: Preferences, Keyboard shortcuts and About (Nodalia's ≡ menu). The theme
/// is chosen in Preferences only.
fn app_menu(app: &mut LuzApp, ui: &mut egui::Ui, t: &Tokens, full: Rect, x: f32) {
    let r = Rect::from_center_size(pos2(x, full.center().y), vec2(28.0, 28.0));
    let tip = crate::i18n::tr("Main menu");
    let resp = ui.interact(r, egui::Id::unique(("top", "menu")), Sense::click());
    crate::widgets::announce(&resp, tip);
    register(ui, "icon:menu", r);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() || open {
        ui.painter().rect_filled(r, 8.0, t.hover);
    }
    paint(ui.painter(), r.shrink(5.0), Icon::Menu, if resp.hovered() || open { t.text } else { t.icon });
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    // without a native menu bar (web, Windows, Linux) the whole menu bar lives in here
    let bar_bottom = Some(full.bottom());
    egui::Popup::menu(&resp).show(|ui| {
        if !app.native_menu {
            crate::menubar::show_in_menu(app, ui, bar_bottom);
            ui.separator();
        }
        for (id, label, cmd) in [
            ("menu:preferences", "Preferences…", "app.settings"),
            ("menu:shortcuts", "Keyboard Shortcuts", "app.shortcuts"),
            ("menu:about", "About Luz", "app.about"),
        ] {
            let mut button = egui::Button::new(crate::i18n::tr(label));
            if let Some(sc) = crate::shortcuts::shortcut_of(&app.ui.settings.keymap, cmd) {
                button = button.shortcut_text(crate::menubar::shortcut_text(sc, mac));
            }
            let item = ui.add(button);
            register(ui, id, item.rect);
            if item.clicked() {
                let _ = app.run(cmd, json!({}));
                ui.close();
            }
        }
    });
}

/// Tooltip for the warning cloud icon: `n` changes held in memory because saving failed with `e`.
fn unsaved_tip(n: usize, e: &str) -> String {
    let s = crate::i18n::plural_s(n);
    let it = if n == 1 { "it" } else { "them" };
    crate::i18n::tr_format!(
        "{n} change{} saved in memory but not written to disk: {e}\nLuz retries automatically; quitting now would lose {}.",
        s,
        it,
        e = e,
        n = n
    )
}
