//! The launcher window.

use std::cell::{Cell, RefCell};
use std::process::Command;
use std::rc::Rc;

use eframe::egui::{self, Color32, TextureHandle};

use crate::capture::{Capture, Input, Outcome};
use crate::controls::{ACTIONS, Controls, Group, SPEEDRUN, UNBOUND};
use crate::display::{
    CHOICES, COLOR_LABELS, COLOR_PRESETS, Display, Id, LANGUAGES, TOGGLES, Toggle,
};
use crate::paths::Paths;
use crate::system::{System, resolutions};
use crate::{controls, files};

const SPEEDRUN_GUIDE: &str =
    "https://web.archive.org/web/20221015040849/https://www.speedrun.com/arkhamcity/guide/xiqk2";

/// State shared with the event loop wrapper in `main`.
#[derive(Clone, Default)]
pub struct Shared {
    pub inputs: Rc<RefCell<Vec<Input>>>,
    pub launch: Rc<Cell<bool>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Display,
    Controls,
    Extra,
    About,
}

enum Dialog {
    Message(String, String),
    ConfirmManual,
    ConfirmSpeedrun,
    Capture(usize, Capture),
}

struct Images {
    start: [TextureHandle; 3],
    colors: [TextureHandle; 6],
}

impl Images {
    fn load(ctx: &egui::Context) -> Self {
        let load = |name: &str, bytes: &[u8]| {
            let image = image::load_from_memory(bytes)
                .expect("embedded image is valid")
                .to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            ctx.load_texture(
                name,
                egui::ColorImage::from_rgba_unmultiplied(size, &image),
                egui::TextureOptions::LINEAR,
            )
        };
        macro_rules! texture {
            ($name:literal) => {
                load(
                    $name,
                    include_bytes!(concat!("../assets/images/", $name, ".jpg")),
                )
            };
        }
        Self {
            start: [texture!("Phase1"), texture!("Phase2"), texture!("Phase3")],
            // Same order as COLOR_PRESETS.
            colors: [
                texture!("Default_2"),
                texture!("Monochrome_2"),
                texture!("Muted_2"),
                texture!("Log_1_2"),
                texture!("Log_2_2"),
                texture!("High_Contrast_2"),
            ],
        }
    }
}

/// Everything that can only exist once the config folder has been found and read.
struct Settings {
    paths: Paths,
    display: Display,
    controls: Controls,
    catwoman: bool,
    display_dirty: bool,
    controls_dirty: bool,
    resolutions: Vec<(u32, u32)>,
}

impl Settings {
    fn load(paths: Paths) -> std::io::Result<Self> {
        files::ensure_config_files(&paths)?;
        let display = Display::load(&paths)?;
        let controls = Controls::load(&paths)?;
        controls.write_bm_input(&paths, &controls::read_user_input(&paths)?)?;
        Ok(Self {
            catwoman: files::catwoman_enabled(&paths)?,
            resolutions: resolutions(display.resolution),
            display,
            controls,
            display_dirty: false,
            controls_dirty: false,
            paths,
        })
    }

    fn dirty(&self) -> bool {
        self.display_dirty || self.controls_dirty
    }

    fn apply(&mut self) -> std::io::Result<()> {
        if self.display_dirty {
            self.display.save(&self.paths)?;
            self.display_dirty = false;
        }
        if self.controls_dirty {
            self.controls.save(&self.paths)?;
            self.controls_dirty = false;
        }
        Ok(())
    }
}

pub struct Launcher {
    shared: Shared,
    settings: Option<Settings>,
    system: System,
    images: Images,
    tab: Tab,
    dialog: Option<Dialog>,
    warned_speedrun: bool,
    /// Whether Steam passed us a command to run.
    can_launch: bool,
}

impl Launcher {
    pub fn new(
        ctx: &egui::Context,
        shared: Shared,
        paths: Result<Paths, String>,
        can_launch: bool,
    ) -> Self {
        let mut problems = Vec::new();
        let settings = paths.and_then(|paths| {
            if let Err(e) = files::ensure_custom_files(&paths) {
                problems.push(format!("Could not create the custom command files: {e}"));
            }
            if let Err(e) = files::fix_lighting(&paths) {
                problems.push(format!("Could not apply the DX11 lighting fix: {e}"));
            }
            if paths.game_exe().is_none() {
                problems.push(
                    "BatmanAC.exe was not found. Use --game-dir to point at the game.".to_owned(),
                );
            }
            let dir = paths.config_dir.clone();
            Settings::load(paths)
                .map_err(|e| format!("Could not load the settings in {}: {e}", dir.display()))
        });
        let settings = settings.map_err(|e| problems.push(e)).ok();
        for problem in &problems {
            eprintln!("{problem}");
        }
        Self {
            shared,
            settings,
            system: System::detect(),
            images: Images::load(ctx),
            tab: Tab::Display,
            dialog: (!problems.is_empty())
                .then(|| Dialog::Message("Warning".to_owned(), problems.join("\n\n"))),
            warned_speedrun: false,
            can_launch,
        }
    }

    fn error(&mut self, message: impl Into<String>) {
        let message = message.into();
        eprintln!("{message}");
        self.dialog = Some(Dialog::Message("Error".to_owned(), message));
    }

    fn apply(&mut self) -> bool {
        match self.settings.as_mut().map(Settings::apply) {
            Some(Err(e)) => {
                self.error(format!("Could not save the settings: {e}"));
                false
            }
            _ => true,
        }
    }

    fn start_game(&mut self, ctx: &egui::Context) {
        if !self.apply() {
            return;
        }
        if !self.can_launch {
            let exe = std::env::current_exe()
                .map_or_else(|_| "bmlauncher".to_owned(), |p| p.display().to_string());
            self.dialog = Some(Dialog::Message(
                "Start the game from Steam".to_owned(),
                format!(
                    "Your settings are saved. To start the game from this window, set the game's Steam launch options to:\n\n\"{exe}\" %command%"
                ),
            ));
            return;
        }
        self.shared.launch.set(true);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let mut apply = false;
        let mut manual = false;
        if let Some(s) = &mut self.settings {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let (text, tip) = if s.display.texture_fix {
                        ("DISABLE TEXTURE PACK FIX", "Disable Texture Pack Fix. It is currently enabled.")
                    } else {
                        ("ENABLE TEXTURE PACK FIX", "Enable for HD Texture Pack support. Raises the maximum texture resolution rendered by the game.")
                    };
                    if ui.button(text).on_hover_text(tip).clicked() {
                        s.display.toggle_texture_fix();
                        s.display_dirty = true;
                    }
                    let plus = egui::Checkbox::new(&mut s.display.texture_plus, "Enable Texture Pack Plus");
                    let response = ui
                        .add_enabled(s.display.texture_fix, plus)
                        .on_hover_text("Only enable if 'HD Texture Pack Plus' is installed, or will result in graphical errors.");
                    s.display_dirty |= response.changed();
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let size = egui::vec2(180.0, 44.0);
                    apply = ui
                        .add_enabled(s.dirty(), egui::Button::new("APPLY SETTINGS").min_size(size))
                        .on_hover_text("Applies all settings.")
                        .clicked();
                    manual = ui
                        .add(egui::Button::new("MANUAL MODE").min_size(size))
                        .on_hover_text("This disables the read-only flag of the configuration files to allow for manual editing.")
                        .clicked();
                });
            });
        }
        if apply {
            self.apply();
        }
        if manual {
            self.dialog = Some(Dialog::ConfirmManual);
        }

        ui.add_space(4.0);
        let width = ui.available_width();
        let size = egui::vec2(width, width / 10.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let phase = if response.is_pointer_button_down_on() {
            2
        } else {
            usize::from(response.hovered())
        };
        egui::Image::new((self.images.start[phase].id(), size)).paint_at(ui, rect);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Start game"));
        if response.clicked() {
            self.start_game(ui.ctx());
        }
        ui.horizontal(|ui| {
            ui.small(format!("CPU: {}", self.system.cpu));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.small(format!("GPU: {}", self.system.gpu));
            });
        });
    }

    fn display_tab(&mut self, ui: &mut egui::Ui) {
        let nvidia = self.system.nvidia;
        let Some(s) = &mut self.settings else { return };
        let mut changed = false;
        let mut reset = false;
        let d = &mut s.display;

        section(ui, "BASIC", |ui| {
            egui::Grid::new("basic").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Resolution").on_hover_text("Select rendering resolution.");
                egui::ComboBox::from_id_salt("resolution")
                    .width(150.0)
                    .selected_text(format!("{}x{}", d.resolution.0, d.resolution.1))
                    .show_ui(ui, |ui| {
                        for &(w, h) in &s.resolutions {
                            changed |= ui
                                .selectable_value(&mut d.resolution, (w, h), format!("{w}x{h}"))
                                .changed();
                        }
                    });
                ui.label("Fullscreen").on_hover_text("Press 'scroll lock' in-game to switch between fullscreen and windowed mode.");
                changed |= enabled_combo(ui, "fullscreen", &mut d.fullscreen);
                ui.end_row();

                ui.label("Vertical Sync").on_hover_text("Enable to eliminate screen tearing.");
                changed |= enabled_combo(ui, "vsync", &mut d.vsync);
                changed |= choice_row(ui, d, Id::Detail, true);
                ui.end_row();

                let tip = "Limits amount of rendered frames per second. The value should be the refresh rate of the panel or higher.\n- Entering values lower than 25 will reset the setting to the default value (60).";
                ui.label("Framerate Limit").on_hover_text(tip);
                let cap = egui::TextEdit::singleline(&mut d.frame_cap)
                    .char_limit(3)
                    .desired_width(40.0);
                if ui.add(cap).on_hover_text(tip).changed() {
                    d.frame_cap.retain(|c| c.is_ascii_digit());
                    changed = true;
                }
                ui.label("Language").on_hover_text("Sets the voice and text language of the game.");
                egui::ComboBox::from_id_salt("language")
                    .width(150.0)
                    .selected_text(LANGUAGES[d.language].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, name)) in LANGUAGES.iter().enumerate() {
                            changed |= ui.selectable_value(&mut d.language, i, *name).changed();
                        }
                    });
                ui.end_row();
            });
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut d.dx11, "DirectX 11 Features")
                    .on_hover_text("Enables HBAO, Multi-View Soft Shadows and Tessellation.\n\n- This option will run the game in DirectX 11. Disable for DirectX 9 API.")
                    .changed();
                let intro = egui::Checkbox::new(&mut d.skip_intro, "Disable Startup Movies");
                changed |= ui
                    .add_enabled(s.paths.game_exe().is_some(), intro)
                    .on_hover_text("Skips intro logos.")
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    reset = ui
                        .button("RESET DISPLAY")
                        .on_hover_text("Resets display settings to their defaults.")
                        .clicked();
                });
            });
        });

        section(ui, "GRAPHICS PRESETS", |ui| {
            ui.columns(3, |columns| {
                let button = |ui: &mut egui::Ui, text: &str, tip: &str| {
                    let size = egui::vec2(ui.available_width(), 28.0);
                    ui.add_sized(size, egui::Button::new(text)).on_hover_text(tip).clicked()
                };
                if button(&mut columns[0], "VANILLA", "Maximum graphics settings the vanilla launcher permits (excluding Anti-Aliasing).\n- Use as a reference point or for comparisons with upgraded settings.") {
                    d.preset_vanilla();
                    changed = true;
                }
                if button(&mut columns[1], "OPTIMIZED", "More balanced and performant settings.\n- Recommended baseline for improved graphics.") {
                    d.preset_optimized(nvidia);
                    changed = true;
                }
                if button(&mut columns[2], "ULTRA", "Graphics are pushed significantly.") {
                    d.preset_ultra(nvidia);
                    changed = true;
                }
            });
        });

        section(ui, "ADVANCED", |ui| {
            egui::Grid::new("toggles")
                .num_columns(5)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    for (i, ((label, _, tip), value)) in
                        TOGGLES.iter().zip(&mut d.toggles).enumerate()
                    {
                        changed |= ui.checkbox(value, *label).on_hover_text(*tip).changed();
                        if i % 5 == 4 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(6.0);
            egui::Grid::new("advanced")
                .num_columns(4)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    use Id::*;
                    let dx11 = d.dx11;
                    for (left, right) in [
                        (AntiAliasing, Anisotropy),
                        (PoolSize, Tessellation),
                        (Mvss, ShadowQuality),
                        (Hbao, ShadowSoftness),
                        (PhysX, RenderDistance),
                    ] {
                        for id in [left, right] {
                            let needs_dx11 =
                                matches!(id, Mvss | Hbao | Tessellation | ShadowSoftness);
                            changed |= choice_row(ui, d, id, dx11 || !needs_dx11);
                        }
                        ui.end_row();
                    }
                });
        });

        let dof = d.toggles[Toggle::DepthOfField as usize];
        let title = if dof {
            "ADVANCED COLOR SETTINGS"
        } else {
            "ADVANCED COLOR SETTINGS ('Depth of Field' must be enabled to edit.)"
        };
        let images = &self.images;
        section(ui, title, |ui| {
            ui.add_enabled_ui(dof, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for ((name, values), image) in COLOR_PRESETS.iter().zip(&images.colors) {
                        let response = ui.button(*name).on_hover_ui(|ui| {
                            ui.image((image.id(), egui::vec2(384.0, 384.0)));
                        });
                        if response.clicked() {
                            d.colors = *values;
                            changed = true;
                        }
                    }
                });
                for (label, value) in COLOR_LABELS.iter().zip(&mut d.colors) {
                    ui.horizontal(|ui| {
                        ui.add_sized([90.0, 18.0], egui::Label::new(*label));
                        changed |= ui
                            .add(egui::Slider::new(value, 0..=125).suffix("%"))
                            .changed();
                    });
                }
            });
        });

        if changed {
            d.enforce_constraints();
            s.display_dirty = true;
        }
        if reset {
            match Display::reset(&s.paths) {
                Ok(display) => {
                    s.display = display;
                    s.display_dirty = false;
                }
                Err(e) => self.error(format!("Could not reset the display settings: {e}")),
            }
        }
    }

    /// One button per action in `group`. Returns the action that was clicked.
    fn bindings(&self, ui: &mut egui::Ui, group: Group) -> Option<usize> {
        let s = self.settings.as_ref()?;
        let mut clicked = None;
        egui::Grid::new(("bindings", group as u8))
            .num_columns(4)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                let actions = ACTIONS.iter().enumerate().filter(|(_, a)| a.group == group);
                for (column, (i, action)) in actions.enumerate() {
                    let binding = &s.controls.bindings[i];
                    let mut text = egui::RichText::new(binding);
                    if binding == UNBOUND {
                        text = text.color(Color32::from_rgb(190, 60, 60));
                    }
                    let mut label = ui.label(action.label);
                    let mut button = ui.add_sized([150.0, 24.0], egui::Button::new(text));
                    if !action.tip.is_empty() {
                        label = label.on_hover_text(action.tip);
                        button = button.on_hover_text(action.tip);
                    }
                    if i == SPEEDRUN && (label.secondary_clicked() || button.secondary_clicked()) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(SPEEDRUN_GUIDE));
                    }
                    if button.clicked() {
                        clicked = Some(i);
                    }
                    if column % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        clicked
    }

    fn begin_capture(&mut self, ctx: &egui::Context, action: usize) {
        if let Some(focused) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(focused));
        }
        self.dialog = Some(if action == SPEEDRUN && !self.warned_speedrun {
            Dialog::ConfirmSpeedrun
        } else {
            Dialog::Capture(action, Capture::default())
        });
    }

    fn controls_tab(&mut self, ui: &mut egui::Ui) {
        let mut clicked = None;
        section(ui, "MAIN", |ui| clicked = self.bindings(ui, Group::Main));
        section(ui, "SPECIAL", |ui| {
            clicked = self.bindings(ui, Group::Special).or(clicked);
        });
        if let Some(action) = clicked {
            self.begin_capture(ui.ctx(), action);
        }
        self.reset_controls_button(ui);
    }

    fn reset_controls_button(&mut self, ui: &mut egui::Ui) {
        let size = egui::vec2(ui.available_width(), 32.0);
        let button = ui
            .add_sized(size, egui::Button::new("RESET CONTROLS"))
            .on_hover_text(
                "Reverts keyboard mapping to vanilla setting. Will affect extra settings.",
            );
        if !button.clicked() {
            return;
        }
        let Some(s) = &mut self.settings else { return };
        match Controls::reset(&s.paths) {
            Ok(controls) => {
                s.controls = controls;
                s.controls_dirty = false;
            }
            Err(e) => self.error(format!("Could not reset the controls: {e}")),
        }
    }

    fn extra_tab(&mut self, ui: &mut egui::Ui) {
        let mut clicked = None;
        section(ui, "MAIN", |ui| clicked = self.bindings(ui, Group::Extra));
        if let Some(action) = clicked {
            self.begin_capture(ui.ctx(), action);
        }
        let Some(s) = &mut self.settings else { return };
        let mut catwoman_error = None;
        section(ui, "SETTINGS", |ui| {
            let c = &mut s.controls;
            let mut changed = false;
            for (i, value) in c.fov.iter_mut().enumerate() {
                let slider =
                    egui::Slider::new(value, 75..=150).text(format!("Custom FoV {} Value", i + 1));
                changed |= ui.add(slider).changed();
            }
            changed |= ui
                .add(egui::Slider::new(&mut c.sensitivity, 1..=100).text("Mouse Sensitivity"))
                .on_hover_text("Higher values will increase in-game mouse sensitivity. '30' is the vanilla value.")
                .changed();
            changed |= ui.checkbox(&mut c.smoothing, "Mouse Smoothing").changed();
            s.controls_dirty |= changed;

            let catwoman = ui
                .checkbox(&mut s.catwoman, "Catwoman Story DLC")
                .on_hover_text("Disabling this setting will disable Catwoman's story missions during the campaign.\nCatwoman's challenge maps will still be playable.\n\nThe change will be applied instantly.");
            if catwoman.changed()
                && let Err(e) = files::set_catwoman(&s.paths, s.catwoman)
            {
                s.catwoman = !s.catwoman;
                catwoman_error = Some(format!("Could not update BmGame.ini: {e}"));
            }
        });
        if let Some(message) = catwoman_error {
            self.error(message);
        }
    }

    fn about_tab(ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(120.0);
            ui.heading("City Launcher — Rust port");
            ui.label("Original launcher developed by Neato");
            ui.hyperlink_to("Project page", "https://neatodev.github.io/CityLauncher/");
            ui.hyperlink_to("Neato", "https://www.nexusmods.com/users/81089053");
            ui.hyperlink_to("GPUnity", "https://www.youtube.com/c/GPUnity");
            ui.hyperlink_to("Support Neato", "https://ko-fi.com/neatodev");
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context, inputs: Vec<Input>) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut keep = true;
        match &mut dialog {
            Dialog::Message(title, message) => {
                modal(ctx, title, |ui| {
                    ui.label(message.as_str());
                    keep = !ui.button("OK").clicked();
                });
            }
            Dialog::ConfirmManual => {
                let mut confirmed = false;
                modal(ctx, "Enable Manual Editing", |ui| {
                    ui.label("This option removes the 'read-only' flag of the configuration files, allowing for manual edits.\nStarting the game through the launcher will re-add the 'read-only' flag, so make any desired edits before that.\n\nClicking 'Yes' will remove the flag, close the application and open your config directory.");
                    ui.horizontal(|ui| {
                        confirmed = ui.button("Yes").clicked();
                        keep = !(confirmed || ui.button("No").clicked());
                    });
                });
                if confirmed && let Some(s) = &self.settings {
                    if let Err(e) = files::unlock_configs(&s.paths) {
                        self.error(format!("Could not unlock the configuration files: {e}"));
                        return;
                    }
                    if let Err(e) = Command::new("xdg-open").arg(&s.paths.config_dir).spawn() {
                        self.error(format!(
                            "Could not open {}: {e}",
                            s.paths.config_dir.display()
                        ));
                        return;
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Dialog::ConfirmSpeedrun => {
                let mut confirmed = false;
                modal(ctx, "May affect existing keybinds", |ui| {
                    ui.label("Assigning a key to the 'Speedrun' option may unbind existing keybinds you've already set up in preparation. Simply re-assign them, the 'Speedrun' option will stay unaffected.");
                    ui.horizontal(|ui| {
                        confirmed = ui.button("OK").clicked();
                        keep = !(confirmed || ui.button("Cancel").clicked());
                    });
                });
                if confirmed {
                    self.warned_speedrun = true;
                    self.dialog = Some(Dialog::Capture(SPEEDRUN, Capture::default()));
                    return;
                }
            }
            Dialog::Capture(action, capture) => {
                for input in inputs {
                    match capture.feed(input) {
                        Outcome::Pending => continue,
                        Outcome::Cancel => {}
                        Outcome::Assign(binding) => {
                            if let Some(s) = &mut self.settings {
                                s.controls.assign(*action, &binding);
                                s.controls_dirty = true;
                            }
                        }
                    }
                    keep = false;
                    break;
                }
                if keep {
                    modal(ctx, ACTIONS[*action].label, |ui| {
                        ui.label("Press a key or mouse button.");
                        ui.heading(capture.preview());
                        ui.label("Enter: confirm    Backspace: unbind    Escape: cancel");
                    });
                }
            }
        }
        if keep {
            self.dialog = Some(dialog);
        } else {
            ctx.request_repaint();
        }
    }
}

impl eframe::App for Launcher {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Keys pressed for a binding must not also drive the widgets.
        if matches!(self.dialog, Some(Dialog::Capture(..))) {
            raw.events
                .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Taken before drawing, so the click that opens the dialog is not captured by it.
        let inputs = std::mem::take(&mut *self.shared.inputs.borrow_mut());
        let capturing = matches!(self.dialog, Some(Dialog::Capture(..)));

        egui::Panel::bottom("footer").show(ui, |ui| self.footer(ui));
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (tab, name) in [
                    (Tab::Display, "DISPLAY"),
                    (Tab::Controls, "CONTROLS"),
                    (Tab::Extra, "EXTRA"),
                    (Tab::About, "ABOUT"),
                ] {
                    ui.selectable_value(&mut self.tab, tab, egui::RichText::new(name).heading());
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(self.tab as u8)
                .auto_shrink(false)
                .show(ui, |ui| match self.tab {
                    Tab::Display => self.display_tab(ui),
                    Tab::Controls => self.controls_tab(ui),
                    Tab::Extra => self.extra_tab(ui),
                    Tab::About => Self::about_tab(ui),
                });
        });
        self.dialogs(ui.ctx(), if capturing { inputs } else { Vec::new() });
    }
}

fn section(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong(title);
        contents(ui);
    });
    ui.add_space(4.0);
}

fn modal(ctx: &egui::Context, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Modal::new(egui::Id::unique("dialog")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.heading(title);
        ui.add_space(6.0);
        contents(ui);
    });
}

fn enabled_combo(ui: &mut egui::Ui, id: &str, value: &mut bool) -> bool {
    let name = |on: bool| if on { "Enabled" } else { "Disabled" };
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .width(150.0)
        .selected_text(name(*value))
        .show_ui(ui, |ui| {
            for option in [true, false] {
                changed |= ui.selectable_value(value, option, name(option)).changed();
            }
        });
    changed
}

/// A label and dropdown occupying two grid cells.
fn choice_row(ui: &mut egui::Ui, display: &mut Display, id: Id, enabled: bool) -> bool {
    let index = id as usize;
    let choice = &CHOICES[index];
    let selected = &mut display.choices[index];
    let mut changed = false;
    ui.label(choice.label).on_hover_text(choice.tip);
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(choice.label)
            .width(150.0)
            .selected_text(choice.options[*selected].0)
            .show_ui(ui, |ui| {
                for (i, (name, _)) in choice.options.iter().enumerate() {
                    changed |= ui.selectable_value(selected, i, *name).changed();
                }
            })
            .response
            .on_hover_text(choice.tip);
    });
    changed
}
