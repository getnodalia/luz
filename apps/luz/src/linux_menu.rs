//! The Linux desktop's global menu: Luz's menus exported to the desktop's top bar through
//! `nodalia-global-menu`, the exporter every Nodalia app shares. The menus are the in-window
//! bar's ([`menu_bar`]); this file maps them to the exporter's menus, and a chosen item runs as a
//! native menu's does ([`luz_ui_egui::menubar::run_native_command`]).
//!
//! Only a registrar that pairs a menu with its window by process (Nodalix's) shows it. With any
//! other registrar, none, or one that goes away, the menus stay in (or come back to) the window.
//! Keys stay with the window: the shortcuts run as they do without a global menu.

use std::collections::HashMap;

use luz_ui_egui::LuzApp;
use luz_ui_egui::menubar::{MenuNode, NativeCommand, display_item_label, menu_bar, run_item, run_native_command};
use nodalia_global_menu::{Action, Entry, GlobalMenu as Exporter, Menu};
use serde_json::{Value, json};

/// A command and its parameters, by the id the exporter reports.
type Commands = HashMap<String, (String, Value)>;

/// The exporter's menus for the bar, and the command behind each item. An item's id is its
/// position in the tree, so the same tree always gets the same ids; an empty menu is left out.
fn menus(bar: &[(String, Vec<MenuNode>)]) -> (Vec<Menu>, Commands) {
    fn level(nodes: &[MenuNode], next: &mut u32, commands: &mut Commands) -> Vec<Entry> {
        nodes
            .iter()
            .map(|node| match node {
                MenuNode::Item { id, params, label, enabled, checked, .. } => {
                    let key = format!("item.{next}");
                    *next = next.saturating_add(1);
                    commands.insert(key.clone(), (id.clone(), params.clone()));
                    let mut action = Action::new(key, display_item_label(id, params, label).to_string()).enabled(*enabled);
                    if let Some(on) = checked {
                        action = action.checked(*on);
                    }
                    Entry::Action(action)
                }
                MenuNode::Separator => Entry::Separator,
                MenuNode::Submenu { label, children } => {
                    Entry::Submenu(Menu::new(luz_ui_egui::i18n::tr(label).to_string(), level(children, next, commands)))
                }
            })
            .collect()
    }
    let (mut next, mut commands) = (1u32, Commands::new());
    let menus = bar
        .iter()
        .filter(|(_, nodes)| !nodes.is_empty())
        .map(|(title, nodes)| Menu::new(luz_ui_egui::i18n::tr(title).to_string(), level(nodes, &mut next, &mut commands)))
        .collect();
    (menus, commands)
}

/// The global menu, kept by the app for its lifetime.
pub struct GlobalMenu {
    exporter: Exporter,
    /// The command behind each item the desktop shows.
    commands: Commands,
}

impl GlobalMenu {
    /// Export the menus and register them with the desktop's registrar, now and whenever a
    /// registrar appears. `None` (the menus stay in the window) without a session bus.
    pub fn install(ctx: &egui::Context, app: &LuzApp) -> Option<Self> {
        let (menus, commands) = menus(&menu_bar(app));
        let wake = ctx.clone();
        let exporter = Exporter::start(&menus, move || wake.request_repaint())?;
        Some(Self { exporter, commands })
    }

    /// Once a frame: run the chosen items, hide the in-window menus while the desktop shows
    /// them, and take a changed menu tree to the desktop.
    pub fn update(&mut self, app: &mut LuzApp) {
        for id in self.exporter.take() {
            let Some((cmd, params)) = self.commands.get(&id).cloned() else { continue };
            if run_native_command(app, &cmd, params) == NativeCommand::Quit {
                // Quit from the top bar quits as the in-window item does, through the same
                // unsaved-changes check.
                let _ = run_item(app, "app.quit", json!({}));
            }
        }
        app.native_menu = self.exporter.shown();
        let (menus, commands) = menus(&menu_bar(app));
        self.commands = commands;
        self.exporter.update(&menus);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, label: &str, enabled: bool) -> MenuNode {
        MenuNode::Item { id: id.into(), params: Value::Null, label: label.into(), shortcut: None, enabled, checked: Some(false) }
    }

    fn bar() -> Vec<(String, Vec<MenuNode>)> {
        vec![
            (
                "File".into(),
                vec![
                    item("file.import", "Import_Photos", true),
                    MenuNode::Separator,
                    MenuNode::Submenu {
                        label: "Open Recent".into(),
                        children: vec![item("app.quit", "Quit Luz", true), item("x.off", "Off", false)],
                    },
                ],
            ),
            ("Empty".into(), Vec::new()),
            ("Edit".into(), vec![item("edit.undo", "Undo", true)]),
        ]
    }

    #[test]
    fn menus_follow_the_in_window_bar() {
        let (menus, commands) = menus(&bar());
        // An empty menu is left out.
        assert_eq!(menus.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), vec!["File", "Edit"]);
        let file = &menus[0].entries;
        assert_eq!(file.len(), 3);
        assert_eq!(file[0], Entry::Action(Action::new("item.1", "Import_Photos").enabled(true).checked(false)));
        assert_eq!(file[1], Entry::Separator);
        let Entry::Submenu(recent) = &file[2] else { panic!("Open Recent is a submenu") };
        assert_eq!(recent.entries.len(), 2);
        // Every item answers with the command behind it.
        assert_eq!(commands.get("item.1").map(|(c, _)| c.as_str()), Some("file.import"));
        assert_eq!(commands.get("item.2").map(|(c, _)| c.as_str()), Some("app.quit"));
        assert_eq!(commands.get("item.4").map(|(c, _)| c.as_str()), Some("edit.undo"));
    }
}
