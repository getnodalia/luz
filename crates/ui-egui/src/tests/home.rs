//! The Home screen and the Library/Develop capsule.

use crate::headless::Headless;
use crate::state::{RightPanel, ViewMode};
use crate::{LuzApp, Services};
use serde_json::json;
use std::time::Duration;

const T: Duration = Duration::from_secs(5);

fn app() -> Headless {
    let app = LuzApp::new(luz_engine::Session::with_demo(), Services { png: None, ..Default::default() });
    let mut h = Headless::new(app, [1400.0, 900.0], 1.0);
    h.settle(Duration::from_secs(60));
    h
}

fn click(h: &mut Headless, id: &str) {
    let r = h.request("ui.clickWidget", json!({"id": id}), T);
    assert_eq!(r["ok"], true, "{id}: {r}");
    h.step();
    h.step();
}

fn shown(h: &Headless, id: &str) -> bool {
    h.app.widgets.iter().any(|(w, _)| w == id)
}

#[test]
fn home_covers_the_panels_until_the_library_is_chosen() {
    let mut h = app();
    click(&mut h, "icon:home");
    assert!(h.app.ui.home);
    assert!(shown(&h, "home:import") && shown(&h, "home:library") && !shown(&h, "panel:right_panel"));
    click(&mut h, "home:library");
    assert!(!h.app.ui.home && !shown(&h, "home:library"));
    assert_eq!((h.app.ui.view, h.app.ui.left_panel), (ViewMode::PhotoGrid, true));
}

#[test]
fn a_view_or_panel_command_leaves_home() {
    let mut h = app();
    for command in ["view.photoGrid", "view.detail", "panel.info", "view.develop"] {
        h.app.run("view.home", json!({})).unwrap();
        assert!(h.app.ui.home);
        h.app.run(command, json!({})).unwrap();
        assert!(!h.app.ui.home, "{command}");
    }
}

#[test]
fn the_capsule_switches_between_library_and_develop() {
    let mut h = app();
    click(&mut h, "mode:develop");
    let ui = &h.app.ui;
    assert_eq!((ui.view, ui.right, ui.presets, ui.left_panel), (ViewMode::Detail, RightPanel::Edit, true, false));
    click(&mut h, "mode:library");
    let ui = &h.app.ui;
    assert_eq!((ui.view, ui.right, ui.presets, ui.left_panel), (ViewMode::PhotoGrid, RightPanel::Info, false, true));
}

fn widget(h: &Headless, id: &str) -> egui::Rect {
    h.app.widgets.iter().find(|(w, _)| w == id).unwrap_or_else(|| panic!("{id} not shown")).1
}

#[test]
fn the_tools_are_a_row_in_their_island_or_a_rail_without_it() {
    let mut h = app();
    click(&mut h, "mode:develop");
    let (tool, island) = (widget(&h, "icon:edit"), widget(&h, "panel:right_panel"));
    assert!(island.contains_rect(tool), "{tool:?} outside {island:?}");
    h.app.run("view.rightPanel", json!({})).unwrap();
    h.step();
    h.step();
    assert!(!shown(&h, "panel:right_panel"));
    assert!(widget(&h, "icon:edit").left() > 1400.0 - 80.0, "the rail stands in at the window's edge");
}

#[test]
fn panels_have_no_tab_strip_until_panel_tabs_is_turned_on() {
    let mut h = app();
    click(&mut h, "mode:develop");
    let bare = widget(&h, "panel:right_panel").top();
    h.app.run("view.panelTabs", json!({})).unwrap();
    h.step();
    h.step();
    let tabbed = widget(&h, "panel:right_panel").top();
    assert!(tabbed >= bare + 20.0, "{bare} {tabbed}");
}

#[test]
fn homes_tray_shows_the_latest_photos_and_one_opens_to_develop() {
    let mut h = app();
    click(&mut h, "icon:home");
    let id: u64 =
        h.app.widgets.iter().find_map(|(w, _)| w.strip_prefix("home:photo:")).and_then(|n| n.parse().ok()).expect("a recent photo on the tray");
    let newest = h.app.session.catalog.photos().filter(|p| p.in_library()).map(|p| p.imported.clone()).max();
    let shown = h.app.session.catalog.photo(luz_catalog::PhotoId(id)).expect("in the catalog");
    assert_eq!(Some(shown.imported.clone()), newest, "the tray starts with the newest import");
    click(&mut h, &format!("home:photo:{id}"));
    assert!(!h.app.ui.home);
    assert_eq!(h.app.ui.view, ViewMode::Detail);
    assert_eq!(h.app.session.active(), Some(luz_catalog::PhotoId(id)));
}
