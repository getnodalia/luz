//! The Home screen: the Creator Home (`nodalia_theme::creator_start`) with the ways to bring photos
//! in as sheets and the latest ones on its tray.

use egui::Ui;
use luz_catalog::Source;
use nodalia_theme::creator_start as start;
use serde_json::json;

use crate::LuzApp;
use crate::theme::{LUZ, Tokens};

/// The most photos the tray shows; the library has them all.
const RECENT: usize = 24;
/// The thumbnail asked for: twice the tray's picture height, for dense screens.
const THUMB: usize = 480;

/// A way to bring photos in: its automation id, command, name, the line under it and the sheet's shape.
struct Way {
    id: &'static str,
    command: &'static str,
    name: &'static str,
    detail: &'static str,
    size: (u32, u32),
}

/// The ways this build can offer.
fn ways(app: &LuzApp) -> Vec<Way> {
    let mut ways = vec![Way {
        id: "home:import",
        command: "file.addPhotos",
        name: "Import Photos…",
        detail: "From a folder, a card or a camera",
        size: (3000, 2000),
    }];
    if app.services.pick_folder.is_some() {
        ways.push(Way { id: "home:folder", command: "file.addFolder", name: "Import from Folder…", detail: "JPEG, RAW, HEIF", size: (4000, 3000) });
    }
    // the browser build can't read a Lightroom catalog from disk
    if !cfg!(target_arch = "wasm32") {
        ways.push(Way {
            id: "home:lightroom",
            command: "file.importLightroom",
            name: "Lightroom Classic Catalog",
            detail: ".lrcat",
            size: (2400, 2400),
        });
    }
    ways
}

/// A photo on the tray, with its words.
struct Recent {
    id: luz_catalog::PhotoId,
    name: String,
    detail: String,
    path: String,
    shape: egui::Vec2,
}

/// The latest photos in the library, newest import first.
fn recent(app: &LuzApp) -> Vec<Recent> {
    let mut photos: Vec<_> = app.session.catalog.photos().filter(|p| p.in_library()).collect();
    photos.sort_by(|a, b| b.imported.cmp(&a.imported).then_with(|| b.captured.cmp(&a.captured)));
    photos
        .into_iter()
        .take(RECENT)
        .map(|p| Recent {
            id: p.id,
            name: p.file_name.clone(),
            // the day alone: a time would not fit under an upright photo
            detail: p
                .captured
                .as_deref()
                .map(|iso| crate::i18n::display_time(iso.get(..10).unwrap_or(iso)))
                .unwrap_or_else(|| format!("{} × {}", p.width, p.height)),
            path: match &p.source {
                Source::File { path } => path.clone(),
                Source::Demo { .. } => String::new(),
            },
            shape: egui::vec2(p.width.max(1) as f32, p.height.max(1) as f32),
        })
        .collect()
}

/// Draw Home in the central area.
pub fn show(app: &mut LuzApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    crate::widgets::announce_region(ui, egui::accesskit::Role::Main, crate::i18n::tr("Home Screen"));
    let ways = ways(app);
    let sheets: Vec<start::Sheet> =
        ways.iter().map(|w| start::Sheet { name: crate::i18n::tr(w.name), detail: crate::i18n::tr(w.detail), size: w.size }).collect();
    let photos = recent(app);
    let works: Vec<start::Work> = photos
        .iter()
        .map(|p| {
            crate::panels::grid::request_thumb(app, p.id, THUMB, 5);
            let thumb = app.renderer.thumb(p.id).map(|tex| (tex.tex.id(), egui::vec2(tex.size[0] as f32, tex.size[1] as f32)));
            start::Work { title: &p.name, detail: &p.detail, path: &p.path, thumb, size: Some(p.shape), ..Default::default() }
        })
        .collect();
    let shelves = [start::Shelf {
        title: "",
        works: &works,
        empty: crate::i18n::tr("Photos you import show up here. Nothing is copied or moved unless you choose to."),
    }];
    let extras = [crate::i18n::tr("Library")];
    let page = start::Home {
        words: start::words(crate::i18n::language().code()),
        kind: start::Kind::Photo,
        sheets: &sheets,
        custom: false,
        shelves: &shelves,
        extras: &extras,
    };
    let mut colors = nodalia_theme::shell::Colors::new(ui.visuals().dark_mode, LUZ);
    let w = t.window;
    colors.bg = nodalia_theme::Rgba::new(w.r(), w.g(), w.b(), 255);
    let family = t.semibold(12.0).family;
    let style = nodalia_theme::shell::Style::new(colors).strong_family(family.clone()).medium_family(family);
    let mut state = std::mem::take(&mut app.ui.home_start);
    let picked = start::view(ui, &style, LUZ, ui.max_rect(), &page, &mut state);
    for (pick, rect) in state.spots() {
        let id = match *pick {
            start::Pick::Sheet(i) => ways.get(i).map(|w| w.id.to_string()),
            start::Pick::Open => Some("home:other".to_string()),
            start::Pick::Extra(0) => Some("home:library".to_string()),
            start::Pick::Work { index, .. } => photos.get(index).map(|p| format!("home:photo:{}", p.id.0)),
            _ => None,
        };
        if let Some(id) = id {
            crate::widgets::register(ui, &id, *rect);
        }
    }
    app.ui.home_start = state;

    let result = match picked {
        Some(start::Pick::Sheet(i)) => match ways.get(i) {
            Some(way) => app.run(way.command, json!({})),
            None => return,
        },
        Some(start::Pick::Open) => app.run("app.openLibrary", json!({})),
        Some(start::Pick::Extra(0)) => app.run("view.library", json!({})),
        Some(start::Pick::Work { index, .. }) => {
            let Some(photo) = photos.get(index) else { return };
            app.run("library.source", json!({"kind": "all"}))
                .and_then(|_| app.run("library.select", json!({"ids": [photo.id.0], "active": photo.id.0})))
                .and_then(|_| app.run("view.detail", json!({})))
        }
        _ => return,
    };
    if let Err(e) = result {
        app.toast_error(ui.ctx(), e);
    }
}
