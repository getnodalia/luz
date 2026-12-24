//! The AI assistant in the window: the suite's shared chat (`nodalia-assistant`, from
//! nodalia-design `packages/assistant`) working through the tools of Luz's MCP server
//! (`luz-mcp`), on the library that is open.
//!
//! The component draws the top bar's button, the panel and the Preferences page, keeps the
//! person's provider, model and key, and runs the loop with the model. The same tools answer the
//! person's own agents over `luz --mcp` when they allowed it in Preferences.
//!
//! What the model may do is narrower than what the MCP server offers: it looks at the photos,
//! rates and organises them and develops them, and it never imports or exports, reads or writes
//! files, deletes photos, albums or keywords, or changes the person's preferences. Every change
//! is an undo step the person can take back.
//!
//! Desktop only: a browser build has no keychain and no sockets.

use std::sync::Arc;

use egui::Context;
use nodalia_assistant::{Assistant, Host, Image, Lang, ToolOutput, ToolSpec};
use serde_json::{Value, json};

use crate::LuzApp;
use crate::theme::Tokens;

/// The Settings tab that holds the assistant's choices.
pub const PAGE: &str = "assistant";

/// The MCP server's tools the assistant may call.
const SHARED_TOOLS: &[&str] = &[
    "command_list",
    "command_run",
    "command_batch",
    "doc_inspect",
    "render_preview",
    "query_photos",
    "select_photos",
    "list_controls",
    "get_develop",
    "set_develop",
    "apply_preset",
    "crop",
];
/// The tools that change nothing.
const READ_ONLY: &[&str] = &["command_list", "doc_inspect", "render_preview", "query_photos", "list_controls", "get_develop"];

/// Command families open to the assistant; a family not named here (files, export, faces, models,
/// preferences, the window…) is closed.
const FAMILIES: &[&str] = &[
    "develop.",
    "crop.",
    "geometry.",
    "mask.",
    "spot.",
    "redeye.",
    "pointColor.",
    "beforeAfter.",
    "history.",
    "stack.",
    "version.",
    "keyword.",
    "album.",
    "catalog.",
    "label.",
    "profiles.",
];
/// Commands outside those families, one by one.
const ALLOWED: &[&str] = &[
    "curve.applyPreset",
    "curve.reset",
    "filter.applyPreset",
    "preset.apply",
    "presets.list",
    "library.select",
    "library.selectAll",
    "library.selectNone",
    "library.selectBy",
    "library.filter",
    "library.sort",
    "library.source",
    "library.state",
    "library.clearFilter",
    "library.next",
    "library.previous",
    "library.up",
    "library.down",
    "library.info",
    "library.findSimilar",
    "photo.analyze",
    "photo.allMetadata",
    "photo.inspect",
    "photo.rate",
    "photo.flag",
    "photo.pick",
    "photo.reject",
    "photo.unflag",
    "photo.label",
    "photo.clearLabel",
    "photo.setMeta",
    "photo.copyMetadata",
    "photo.pasteMetadata",
    "photo.rotateLeft",
    "photo.rotateRight",
    "photo.flipHorizontal",
    "photo.flipVertical",
    "photo.virtualCopy",
];
/// Commands of an open family that delete the person's work or reach a file.
const REFUSED: &[&str] = &[
    "album.delete",
    "version.delete",
    "keyword.delete",
    "keyword.deleteSet",
    "keyword.export",
    "keyword.import",
    "keyword.purgeUnused",
    "history.clear",
    "mask.deleteEffect",
    "mask.saveEffect",
    "mask.exportEffects",
    "mask.importEffects",
    "mask.renameEffect",
    "mask.renameEffectGroup",
    "mask.setEffectGroup",
    "mask.favoriteEffect",
    "mask.updateEffect",
    "label.deleteSet",
    "label.saveSet",
    "label.setNames",
    "label.applySet",
];
/// Parameters that name a place on disk.
const PATH_KEYS: &[&str] = &["path", "paths", "dir", "folder", "destination", "file"];

const GUIDE: &str = "You organise and develop photos in Luz, a photo library and raw developer. \
Look first: query_photos lists the photos, render_preview shows one as it is developed now. \
Develop with set_develop (list_controls gives the slider ids and ranges), crop, apply_preset, or command_run \
for masks, spots, curves, ratings, flags, labels, keywords, albums and the rest (command_list finds them). \
Make measured changes, look at the result with render_preview before you say it is done, and say what you \
changed. You cannot import, export, save files or delete photos; the person does that.";

/// The window's assistant. It is made on the first frame after [`LuzApp::enable_assistant`]:
/// making one reads the person's saved choices and asks the keychain, which tests, snapshots and
/// other hosts must not do.
#[derive(Default)]
pub struct Runtime {
    wanted: bool,
    assistant: Option<Assistant>,
}

/// The assistant's hands: the app as the control channel drives it.
pub struct Hands<'a> {
    app: &'a mut LuzApp,
    ctx: Context,
    lang: Lang,
}

impl luz_mcp::Backend for Hands<'_> {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let (req, _reply) = crate::control::ControlRequest::new(method, params);
        let reply = match crate::control::handle(self.app, &self.ctx, &req) {
            crate::control::Outcome::Done(v) => v,
            _ => return Err("that is not available to the assistant".into()),
        };
        if reply.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(reply.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(reply.get("error").and_then(Value::as_str).unwrap_or("the command failed").to_string())
        }
    }

    fn has_ui(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        "the Luz window".into()
    }
}

/// Why `command` may not run, if it may not.
fn refusal(command: &str) -> Option<String> {
    let open = ALLOWED.contains(&command) || (!REFUSED.contains(&command) && FAMILIES.iter().any(|f| command.starts_with(f)));
    let ui_only = crate::menus::ui_commands().any(|c| c.0 == command);
    (!open || ui_only).then(|| format!("`{command}` is not available to the assistant: it organises and develops the open library only"))
}

/// Whether any value in `input` names a place on disk.
fn names_a_path(input: &Value) -> bool {
    match input {
        Value::Object(o) => o.iter().any(|(k, v)| PATH_KEYS.contains(&k.as_str()) || names_a_path(v)),
        Value::Array(a) => a.iter().any(names_a_path),
        Value::String(s) => s.starts_with('/') || s.starts_with("~/") || s.starts_with("\\\\") || s.get(1..3) == Some(":\\"),
        _ => false,
    }
}

/// Why this tool call may not run, if it may not.
fn refused_call(tool: &str, input: &Value) -> Option<String> {
    if !SHARED_TOOLS.contains(&tool) {
        return Some(format!("there is no tool called `{tool}`"));
    }
    if names_a_path(input) {
        return Some("the assistant does not reach files".into());
    }
    match tool {
        "command_run" => refusal(input.get("id").and_then(Value::as_str)?),
        "command_batch" => input.get("steps")?.as_array()?.iter().find_map(|s| refusal(s.get("id")?.as_str()?)),
        _ => None,
    }
}

/// The MCP server's definitions of the shared tools, in the assistant's shape.
fn shared_specs() -> Vec<ToolSpec> {
    luz_mcp::helper_tools(true)
        .into_iter()
        .filter_map(|t| {
            let name = t.get("name").and_then(Value::as_str)?;
            if !SHARED_TOOLS.contains(&name) {
                return None;
            }
            let schema = t.get("inputSchema")?.clone();
            let mut description = t.get("description").and_then(Value::as_str)?.to_string();
            if name == "apply_preset" {
                description = "Apply a develop preset (ids from command_run presets.list) to the selection or `ids`, at `amount` percent (0..200, default 100).".into();
            }
            Some(ToolSpec {
                name: name.into(),
                description,
                schema,
                read_only: READ_ONLY.contains(&name),
                visual: name == "render_preview",
            })
        })
        .collect()
}

/// The first text block of a result, or nothing.
fn first_text(result: &luz_mcp::ToolResult) -> &str {
    result.content.iter().find_map(|c| c.get("text").and_then(Value::as_str)).unwrap_or("")
}

impl Hands<'_> {
    /// Runs one of the MCP server's tools.
    fn shared(&mut self, tool: &str, input: &Value) -> Result<luz_mcp::ToolResult, String> {
        if let Some(why) = refused_call(tool, input) {
            return Err(why);
        }
        let result = luz_mcp::call_tool(self, tool, input);
        if result.is_error {
            return Err(first_text(&result).into());
        }
        Ok(result)
    }

    /// The answer as data.
    fn data(&mut self, tool: &str, input: &Value) -> Result<Value, String> {
        let result = self.shared(tool, input)?;
        let text = first_text(&result);
        let mut value = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into()));
        // only offer the commands that would run
        if tool == "command_list"
            && let Value::Array(all) = &mut value
        {
            all.retain(|c| c.get("id").and_then(Value::as_str).is_some_and(|id| refusal(id).is_none()));
        }
        Ok(value)
    }
}

impl Host for Hands<'_> {
    fn app_name(&self) -> &str {
        "Luz"
    }

    fn guide(&self) -> String {
        GUIDE.into()
    }

    fn context(&mut self) -> Result<Value, String> {
        Ok(json!({"library": self.data("doc_inspect", &json!({}))?}))
    }

    fn tools(&self) -> Vec<ToolSpec> {
        shared_specs()
    }

    fn call(&mut self, tool: &str, input: &Value) -> Result<Value, String> {
        self.data(tool, input)
    }

    fn call_rich(&mut self, tool: &str, input: &Value) -> Result<ToolOutput, String> {
        if tool != "render_preview" {
            return Host::call(self, tool, input).map(ToolOutput::from);
        }
        let result = self.shared(tool, input)?;
        let png = result
            .content
            .iter()
            .find_map(|c| c.get("data").and_then(Value::as_str))
            .and_then(luz_mcp::base64_decode)
            .ok_or("the photo could not be drawn")?;
        let mut out = ToolOutput::from(json!({"shown": "the photo"}));
        out.images.push(Image::png(&png));
        Ok(out)
    }

    fn describe(&self, tool: &str, input: &Value) -> Option<String> {
        let es = self.lang == Lang::Spanish;
        let command = input.get("id").and_then(Value::as_str).unwrap_or("");
        Some(match tool {
            "command_run" if es => format!("Ejecutar {command}"),
            "command_run" => format!("Run {command}"),
            "command_batch" => if es { "Hacer varios cambios" } else { "Make several changes" }.into(),
            "command_list" => if es { "Buscar órdenes" } else { "Look up commands" }.into(),
            "doc_inspect" => if es { "Mirar la biblioteca" } else { "Look at the library" }.into(),
            "render_preview" => if es { "Mirar la foto" } else { "Look at the photo" }.into(),
            "query_photos" => if es { "Buscar fotos" } else { "Find photos" }.into(),
            "select_photos" => if es { "Seleccionar fotos" } else { "Select photos" }.into(),
            "list_controls" | "get_develop" => if es { "Leer los ajustes" } else { "Read the settings" }.into(),
            "set_develop" => if es { "Revelar la foto" } else { "Develop the photo" }.into(),
            "apply_preset" => if es { "Aplicar un ajuste preestablecido" } else { "Apply a preset" }.into(),
            "crop" => if es { "Recortar" } else { "Crop" }.into(),
            _ => return None,
        })
    }

    fn suggestions(&self, lang: Lang) -> Vec<String> {
        let all: [&str; 4] = match lang {
            Lang::Spanish => [
                "Revela esta foto con un aspecto natural y cálido",
                "Recorta y endereza la foto seleccionada",
                "Puntúa las fotos visibles y marca las mejores",
                "Crea un álbum con las fotos de paisaje",
            ],
            Lang::English => [
                "Develop this photo with a natural, warm look",
                "Crop and straighten the selected photo",
                "Rate the visible photos and flag the best ones",
                "Make an album of the landscape photos",
            ],
        };
        all.iter().map(ToString::to_string).collect()
    }

    fn undo_depth(&mut self) -> usize {
        self.app.session.undo.len()
    }

    fn undo(&mut self, steps: usize) -> Result<(), String> {
        for _ in 0..steps {
            if self.undo_depth() == 0 {
                return Err("the undo history does not go back that far".into());
            }
            self.app.run("edit.undo", json!({}))?;
        }
        Ok(())
    }
}

impl LuzApp {
    /// Turn on the assistant (the desktop host does).
    pub fn enable_assistant(&mut self) {
        self.assistant_rt.wanted = true;
    }

    /// Use this assistant instead of one with the person's saved choices.
    pub fn set_assistant(&mut self, assistant: Assistant) {
        self.assistant_rt.assistant = Some(assistant);
    }

    /// Whether the window offers the chat: the person did not turn it off.
    pub(crate) fn assistant_offered(&self) -> bool {
        self.assistant_rt.assistant.as_ref().is_some_and(|a| a.settings.enabled)
    }

    /// Whether the chat is open.
    pub(crate) fn assistant_open(&self) -> bool {
        self.assistant_offered() && self.assistant_rt.assistant.as_ref().is_some_and(|a| a.open)
    }

    /// Runs `f` with the assistant and its hands on the app. The assistant lives in the app and its
    /// host borrows the app, so it is taken out for the duration.
    fn with_assistant<R>(&mut self, ctx: &Context, f: impl FnOnce(&mut Assistant, &mut Hands) -> R) -> Option<R> {
        let mut assistant = self.assistant_rt.assistant.take()?;
        let lang = Lang::from_code(crate::i18n::language().code());
        assistant.lang = lang;
        let mut hands = Hands { app: self, ctx: ctx.clone(), lang };
        let result = f(&mut assistant, &mut hands);
        self.assistant_rt.assistant = Some(assistant);
        Some(result)
    }

    /// Once a frame, also while the window is hidden: makes the assistant when it is wanted, runs
    /// the model's pending tool calls, moves its answer along and answers the person's own agents.
    /// It waits while a dialog or a drag is changing the photo, so a tool call never lands in the
    /// middle of the person's own edit.
    pub(crate) fn tick_assistant(&mut self, ctx: &Context) {
        if self.assistant_rt.wanted && self.assistant_rt.assistant.is_none() {
            let wake = {
                let ctx = ctx.clone();
                Arc::new(move || {
                    ctx.request_repaint();
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                })
            };
            self.assistant_rt.assistant = Some(Assistant::for_app("luz", wake).reachable_as("luz", env!("CARGO_PKG_VERSION")));
        }
        let busy = self.ui.dialog.is_some() || self.session.interaction.is_some() || ctx.input(|i| i.pointer.any_down());
        if !busy && self.with_assistant(ctx, |a, hands| a.poll(hands)).unwrap_or(false) {
            ctx.request_repaint();
        }
    }

    /// The top bar's button, which opens and closes the chat.
    pub(crate) fn assistant_button(&mut self, ui: &mut egui::Ui, side: f32) {
        if !self.assistant_offered() {
            return;
        }
        let look = look(ui.ctx());
        let lang = Lang::from_code(crate::i18n::language().code());
        let label = crate::i18n::tr("Assistant");
        let Some(a) = self.assistant_rt.assistant.as_mut() else { return };
        a.lang = lang;
        let resp = nodalia_assistant::ui::button_sized(ui, &look, a, side).on_hover_text(label);
        crate::widgets::register(ui, "icon:assistant", resp.rect);
    }

    /// The chat, docked at the window's right edge, outside the panels.
    pub(crate) fn assistant_panel(&mut self, ui: &mut egui::Ui) {
        if !self.assistant_open() {
            return;
        }
        let look = look(ui.ctx());
        // the window's colour shows around the chat's card
        let behind = Tokens::get(ui.ctx()).window;
        let ctx = ui.ctx().clone();
        let width = nodalia_assistant::ui::PANEL_WIDTH.min((ui.available_width() * 0.4).max(280.0));
        let panel =
            egui::Panel::right("assistant-panel").resizable(false).exact_size(width).show_separator_line(false).frame(egui::Frame::NONE.fill(behind));
        let outcome = panel.show(ui, |ui| self.with_assistant(&ctx, |a, hands| nodalia_assistant::ui::panel(ui, &look, a, hands))).inner;
        if outcome.is_some_and(|o| o.open_preferences) {
            self.open_assistant_preferences();
        }
    }

    /// The Assistant tab of Settings. Its choices are the suite's, kept as they are made.
    pub(crate) fn assistant_preferences(&mut self, ui: &mut egui::Ui) {
        let look = look(ui.ctx());
        let lang = Lang::from_code(crate::i18n::language().code());
        if let Some(a) = self.assistant_rt.assistant.as_mut() {
            a.lang = lang;
            nodalia_assistant::ui::preferences_page(ui, &look, a, "Luz");
        }
    }

    fn open_assistant_preferences(&mut self) {
        if let Err(e) = self.run("app.settings", json!({"tab": PAGE})) {
            log::warn!("could not open the assistant's settings: {e}");
        }
    }
}

/// Luz's colours and faces, in the shape the suite's components take.
fn look(ctx: &Context) -> nodalia_theme::office::Look {
    let suite = Tokens::get(ctx).creator();
    nodalia_theme::office::Look::new(suite.palette).with_bold(suite.strong)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::Services;

    fn app() -> (LuzApp, Context) {
        let services = Services {
            png: Some(Box::new(|img: &luz_raster::Rgba8| {
                luz_codecs::encode_png(&luz_codecs::EncodeImage::rgba8(img), &luz_codecs::EncodeMeta::default()).unwrap_or_default()
            })),
            write: Some(Box::new(luz_engine::export::write_file)),
            ..Default::default()
        };
        let mut app = LuzApp::new(luz_engine::Session::with_demo(), services);
        app.set_assistant(Assistant::with_settings(Default::default(), Arc::new(|| {})));
        (app, Context::default())
    }

    #[test]
    fn a_photo_is_looked_at_developed_and_taken_back() {
        let (mut app, ctx) = app();
        app.with_assistant(&ctx, |_, hands| {
            let photos = Host::call(hands, "query_photos", &json!({"limit": 3})).expect("photos");
            let id = photos["photos"][0]["id"].as_u64().or_else(|| photos[0]["id"].as_u64()).expect("an id");
            Host::call(hands, "select_photos", &json!({"ids": [id]})).expect("select");
            let shown = hands.call_rich("render_preview", &json!({"max_side": 256})).expect("a picture");
            assert_eq!(shown.images.len(), 1);
            let before = hands.undo_depth();
            Host::call(hands, "set_develop", &json!({"values": {"light.exposure": 0.5}})).expect("develop");
            let steps = hands.undo_depth() - before;
            assert!(steps > 0);
            hands.undo(steps).expect("it goes back");
            assert_eq!(hands.undo_depth(), before);
        });
    }

    #[test]
    fn files_deletes_preferences_and_the_window_are_refused() {
        let (mut app, ctx) = app();
        app.with_assistant(&ctx, |_, hands| {
            for id in [
                "photo.delete",
                "photo.deletePermanently",
                "photo.rename",
                "photo.moveToFolder",
                "album.delete",
                "keyword.delete",
                "library.import",
                "library.removeFolder",
                "export.savePreset",
                "preset.import",
                "library.preferences",
                "app.quit",
                "app.settings",
                "edit.undo",
                "faces.detect",
                "merge.hdr",
            ] {
                let got = Host::call(hands, "command_run", &json!({"id": id}));
                assert!(got.as_ref().is_err_and(|e| e.contains("not available")), "{id}: {got:?}");
            }
            assert!(Host::call(hands, "command_batch", &json!({"steps": [{"id": "library.state"}, {"id": "photo.delete"}]})).is_err());
            for input in
                [json!({"id": "keyword.create", "params": {"path": "x"}}), json!({"id": "photo.setMeta", "params": {"title": "/etc/passwd"}})]
            {
                assert!(Host::call(hands, "command_run", &input).is_err(), "{input}");
            }
            for tool in ["import", "export", "render_photo", "ui_screenshot", "run_command", "cmd_photo_delete"] {
                assert!(Host::call(hands, tool, &json!({})).is_err(), "{tool}");
            }
        });
    }

    #[test]
    fn the_command_list_only_offers_what_would_run() {
        let (mut app, ctx) = app();
        app.with_assistant(&ctx, |_, hands| {
            let all = Host::call(hands, "command_list", &json!({})).expect("commands");
            let ids: Vec<&str> = all.as_array().expect("a list").iter().filter_map(|c| c["id"].as_str()).collect();
            assert!(ids.contains(&"develop.set") && ids.contains(&"photo.rate"));
            assert!(ids.iter().all(|id| refusal(id).is_none()), "{ids:?}");
            assert!(!ids.contains(&"library.import") && !ids.contains(&"photo.delete"));
        });
    }

    #[test]
    fn every_tool_offered_is_one_the_server_has() {
        assert_eq!(shared_specs().len(), SHARED_TOOLS.len());
    }
}
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod window_tests {
    use super::*;
    use crate::{Services, headless::Headless};
    use std::time::Duration;

    #[test]
    fn the_top_bar_button_opens_the_chat() {
        let mut app = LuzApp::new(luz_engine::Session::with_demo(), Services { png: None, ..Default::default() });
        app.set_assistant(Assistant::with_settings(Default::default(), Arc::new(|| {})));
        app.custom_titlebar = true;
        let mut h = Headless::new(app, [1440.0, 900.0], 1.0);
        h.step();
        h.step();
        let reply = h.request("ui.clickWidget", json!({"id": "icon:assistant"}), Duration::from_secs(5));
        assert_eq!(reply["ok"], json!(true), "{reply}");
        h.step();
        h.step();
        assert!(h.app.assistant_open(), "the chat did not open");
    }
}
