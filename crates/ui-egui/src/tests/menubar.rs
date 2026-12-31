//! #189: the menus in the main menu (≡) and their submenus stay below the top bar. On a short
//! window a tall menu (Photo) scrolls rather than being slid up over the bar by egui.

use crate::headless::Headless;
use crate::{LuzApp, Services};
use serde_json::json;
use std::time::Duration;

const T: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_secs(10);

fn app(size: [f32; 2]) -> Headless {
    let app = LuzApp::new(luz_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, size, 1.0);
    h.settle(SETTLE);
    h
}

fn widget(h: &Headless, id: &str) -> Option<egui::Rect> {
    h.app.widgets.iter().rev().find(|(w, _)| w == id).map(|(_, r)| *r)
}

fn widgets_with(h: &Headless, prefix: &str) -> Vec<(String, egui::Rect)> {
    h.app.widgets.iter().filter(|(w, _)| w.starts_with(prefix)).cloned().collect()
}

/// The open level `id` hangs below the top bar and ends inside the window.
fn check_bar_clear(h: &Headless, id: &str, what: &str) {
    let level = widget(h, id).unwrap_or_else(|| panic!("{what}: no {id} on screen"));
    let button = widget(h, "icon:menu").unwrap_or_else(|| panic!("{what}: no main menu button"));
    assert!(level.top() >= button.bottom() - 0.5, "{what}: {id} {level:?} covers the top bar {button:?}");
    assert!(level.bottom() <= h.size.y + 0.5, "{what}: {id} {level:?} runs past the window's bottom {}", h.size.y);
}

fn go(h: &mut Headless, method: &str, id: &str) {
    let r = h.request(method, json!({"id": id}), T);
    assert_eq!(r["ok"], true, "{method} {id}: {r}");
    h.settle(SETTLE);
}

/// Open the main menu and the menu `top` in it.
fn open(h: &mut Headless, top: &str) {
    go(h, "ui.clickWidget", "icon:menu");
    go(h, "ui.clickWidget", &format!("menusub:{top}"));
}

#[test]
fn every_menu_is_in_the_main_menu() {
    let mut h = app([1280.0, 703.0]);
    go(&mut h, "ui.clickWidget", "icon:menu");
    for id in [
        "menusub:File",
        "menusub:Edit",
        "menusub:View",
        "menusub:Photo",
        "menusub:Window",
        "menusub:Help",
        "menu:preferences",
        "menu:shortcuts",
        "menu:about",
    ] {
        assert!(widget(&h, id).is_some(), "{id} is in the main menu");
    }
}

#[test]
fn no_menu_or_submenu_covers_the_top_bar() {
    // The reporter's 1280 × 720 display less the title bar, and a shorter window.
    let mut submenus = 0;
    for size in [[1280.0, 703.0], [1160.0, 560.0]] {
        for top in ["Photo", "File", "View"] {
            let what = format!("{size:?} {top}");
            let mut h = app(size);
            open(&mut h, top);
            check_bar_clear(&h, "menu-level:2", &what);
            // Its submenus too: rows low in the menu open upward.
            let level = widget(&h, "menu-level:2").unwrap_or_else(|| panic!("{what}: menu"));
            let rows: Vec<String> = widgets_with(&h, "menusub:").into_iter().filter(|(_, r)| level.contains_rect(*r)).map(|(id, _)| id).collect();
            for row in rows {
                // (a row scrolled out of view can't be hovered)
                if h.request("ui.hoverWidget", json!({"id": row}), T)["ok"] != true {
                    continue;
                }
                h.settle(SETTLE);
                if widget(&h, "menu-level:3").is_some() {
                    check_bar_clear(&h, "menu-level:3", &format!("{what} › {row}"));
                    submenus += 1;
                }
            }
        }
    }
    assert!(submenus >= 6, "opened {submenus} submenus");
}

#[test]
fn a_tall_menu_scrolls_instead_of_growing_past_the_window() {
    let mut h = app([1160.0, 420.0]);
    open(&mut h, "Photo");
    check_bar_clear(&h, "menu-level:2", "420 pt window");
    let level = widget(&h, "menu-level:2").expect("Photo menu");
    // Not every row fits: some are scrolled out of view, none drawn outside the menu.
    let rows: Vec<_> = widgets_with(&h, "menuitem:");
    assert!(rows.iter().any(|(_, r)| !level.contains_rect(*r)), "every row fits a 420 pt window: {rows:?}");
}

#[test]
fn hovering_another_menu_switches_the_open_one() {
    let mut h = app([1280.0, 703.0]);
    open(&mut h, "File");
    for top in ["Edit", "View", "File"] {
        go(&mut h, "ui.hoverWidget", &format!("menusub:{top}"));
        check_bar_clear(&h, "menu-level:2", top);
    }
}

#[test]
fn click_outside_and_escape_close_the_open_menu() {
    let mut h = app([1280.0, 703.0]);
    open(&mut h, "File");
    assert!(egui::Popup::is_any_open(&h.view.ctx));
    let r = h.request("ui.click", json!({"x": 900.0, "y": 600.0}), T);
    assert_eq!(r["ok"], true);
    h.settle(SETTLE);
    assert!(!egui::Popup::is_any_open(&h.view.ctx), "click outside");
    open(&mut h, "Photo");
    let r = h.request("ui.key", json!({"key": "Escape"}), T);
    assert_eq!(r["ok"], true, "{r}");
    h.settle(SETTLE);
    assert!(!egui::Popup::is_any_open(&h.view.ctx), "Escape");
}

// ---- a scrolled menu draws no scrollbar over its rows (issue #691)

/// egui's floating scrollbar sat on the rows' right edge, where the shortcut text ends, and in
/// its wide (hovered) state its background hid the last character. With the pointer resting on
/// the menu, no tall narrow rectangle (a bar's handle or track) is painted along the level's
/// right edge, in a menu that scrolls as in one that fits, and the level is as wide in both.
#[test]
fn a_scrolled_menu_draws_no_scrollbar_over_its_shortcuts() {
    let mut widths = Vec::new();
    for (size, scrolls) in [([1600.0, 700.0], true), ([1600.0, 1400.0], false)] {
        let what = format!("{} pt window", size[1]);
        let mut h = app(size);
        open(&mut h, "View");
        go(&mut h, "ui.hoverWidget", "menu-level:2");
        let level = widget(&h, "menu-level:2").unwrap_or_else(|| panic!("{what}: no View menu"));
        let mut rows = widgets_with(&h, "menusub:");
        rows.retain(|(_, r)| r.left() >= level.left() - 1.0 && r.right() <= level.right() + 1.0);
        assert!(!rows.is_empty(), "{what}: no submenu rows registered");
        assert_eq!(rows.iter().any(|(_, r)| !level.contains_rect(*r)), scrolls, "{what}: scrolls = {scrolls}, level {level:?}");
        widths.push(level.width());
        // a row's hover highlight spans the level; a separator is one point tall; the ▸ of a
        // submenu row and the text are not rectangles: only a scrollbar is tall and narrow there
        let bars: Vec<egui::Rect> = h
            .view
            .painted_shapes()
            .iter()
            .filter_map(|s| match s {
                egui::epaint::Shape::Rect(r) => Some(r.rect),
                _ => None,
            })
            .filter(|r| r.width() <= 14.0 && r.height() > 30.0 && r.left() >= level.right() - 16.0 && r.right() <= level.right() + 0.5)
            .collect();
        assert!(bars.is_empty(), "{what}: a scrollbar is drawn along the menu's right edge: {bars:?}");
    }
    assert!((widths[0] - widths[1]).abs() < 0.5, "a scrolled menu is as wide as one that fits: {widths:?}");
}
