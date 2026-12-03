//! VST3 plug-ins in the window: the list of what is installed, and the controls of
//! a plug-in in use (its knobs, all its settings, and its own window).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use egui::{Ui, vec2};

use super::icons;
use super::studio::Studio;
use super::theme::{self, ACCENT, TEXT, TEXT_DIM, TEXT_FAINT, bold, font};
use crate::plugins::{self, Info, Param, scan::Catalog};

/// Free plug-ins worth trying, for the empty list: (name, what it is, maker, page).
pub const FREE_PICKS: [(&str, &str, &str, &str); 5] = [
    (
        "Valhalla Supermassive",
        "huge reverbs and delays",
        "Valhalla DSP",
        "https://valhalladsp.com/shop/reverb/valhalla-supermassive/",
    ),
    (
        "Valhalla Freq Echo",
        "frequency-shifting echo",
        "Valhalla DSP",
        "https://valhalladsp.com/shop/delay/valhalla-freq-echo/",
    ),
    (
        "Valhalla Space Modulator",
        "flanger and doubler",
        "Valhalla DSP",
        "https://valhalladsp.com/shop/modulation/valhalla-space-modulator/",
    ),
    (
        "Surge XT",
        "a big free synthesizer",
        "Surge Synth Team",
        "https://surge-synthesizer.github.io/",
    ),
    (
        "Vital",
        "a wavetable synthesizer",
        "Matt Tytel",
        "https://vital.audio/",
    ),
];

/// What is installed, found in the background.
#[derive(Default)]
pub struct Shelf {
    pub catalog: Catalog,
    scanning: Option<Receiver<Catalog>>,
    started: bool,
    /// Parameters of plug-ins in use, read now and then (reading takes the plug-in's lock).
    params: HashMap<u64, (Instant, Vec<Param>)>,
    /// The "all settings" window: which plug-in, and the search text.
    pub settings_for: Option<(u64, String)>,
}

impl Shelf {
    /// Start looking, the first time plug-ins are wanted.
    pub fn ensure_scanned(&mut self) {
        if !self.started {
            self.rescan(false);
        }
    }

    pub fn rescan(&mut self, fresh: bool) {
        self.started = true;
        self.scanning = Some(plugins::scan::start(fresh));
    }

    pub fn scanning(&self) -> bool {
        self.scanning.is_some()
    }

    /// Take a finished scan. Call every frame.
    pub fn poll(&mut self) {
        if let Some(rx) = &self.scanning
            && let Ok(c) = rx.try_recv()
        {
            self.catalog = c;
            self.scanning = None;
        }
    }

    /// The parameters of the plug-in `key`, at most a moment old.
    pub fn params(&mut self, studio: &Studio, key: u64) -> Vec<Param> {
        let Some(shared) = studio.plugin(key) else {
            return Vec::new();
        };
        let fresh = self
            .params
            .get(&key)
            .is_some_and(|(at, _)| at.elapsed() < Duration::from_millis(400));
        if !fresh {
            self.params
                .insert(key, (Instant::now(), plugins::params(shared)));
        }
        self.params[&key].1.clone()
    }

    /// Set a parameter, and show the new value right away.
    pub fn set(&mut self, studio: &Studio, key: u64, id: u32, value: f64) {
        if let Some(shared) = studio.plugin(key) {
            plugins::set_param(shared, id, value);
            self.params.remove(&key);
        }
    }
}

/// "Look again" and "Add a folder" buttons, or progress while looking.
pub fn scan_controls(ui: &mut Ui, shelf: &mut Shelf) {
    ui.horizontal(|ui| {
        if shelf.scanning() {
            ui.spinner();
            ui.label(egui::RichText::new("Looking for plug-ins…").color(TEXT_DIM));
            return;
        }
        if ui
            .button(theme::icon_text(icons::REFRESH, "Look again", 12.5, TEXT))
            .on_hover_text("Search the plug-in folders again, including plug-ins seen before")
            .clicked()
        {
            shelf.rescan(true);
        }
        if ui
            .button(theme::icon_text(
                icons::FOLDER_PLUS,
                "Add a folder…",
                12.5,
                TEXT,
            ))
            .on_hover_text("Also look in a folder of your own")
            .clicked()
            && let Some(dir) = rfd::FileDialog::new()
                .set_title("Folder with VST3 plug-ins")
                .pick_folder()
        {
            plugins::scan::add_folder(dir);
            shelf.rescan(false);
        }
    });
}

/// Explains where plug-ins come from, with free ones to try.
pub fn empty_help(ui: &mut Ui, instruments: bool) {
    ui.add_space(6.0);
    let what = if instruments { "instrument" } else { "effect" };
    ui.label(
        egui::RichText::new(format!("No VST3 {what} plug-ins found"))
            .font(bold(14.0))
            .color(TEXT_DIM),
    );
    let folders = plugins::scan::folders(&[])
        .iter()
        .map(|p: &PathBuf| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    ui.label(
        egui::RichText::new(format!(
            "Install plug-ins the usual way and Oxbeat finds them in {folders}."
        ))
        .color(TEXT_FAINT),
    );
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new("Free ones to try")
            .font(bold(12.5))
            .color(TEXT_DIM),
    );
    for (name, what, maker, url) in FREE_PICKS {
        ui.horizontal(|ui| {
            ui.hyperlink_to(name, url);
            ui.label(egui::RichText::new(format!("{what} · {maker}")).color(TEXT_FAINT));
        });
    }
}

/// A list of plug-ins to pick from. Returns the one clicked.
pub fn list(
    ui: &mut Ui,
    shelf: &mut Shelf,
    instruments: bool,
    current: Option<&str>,
) -> Option<Info> {
    shelf.ensure_scanned();
    scan_controls(ui, shelf);
    let found: Vec<Info> = if instruments {
        shelf.catalog.instruments().cloned().collect()
    } else {
        shelf.catalog.effects().cloned().collect()
    };
    let mut picked = None;
    if found.is_empty() && !shelf.scanning() {
        empty_help(ui, instruments);
    }
    for info in found {
        let sel = current == Some(info.sound_id().as_str());
        if super::sound_browser::sound_row(ui, icons::PLUG, &info.name, &info.vendor, sel) {
            picked = Some(info);
        }
    }
    if !shelf.catalog.failed.is_empty() {
        ui.add_space(6.0);
        let names: Vec<String> = shelf
            .catalog
            .failed
            .iter()
            .map(|(p, why)| {
                format!(
                    "{}: {why}",
                    p.file_stem().unwrap_or_default().to_string_lossy()
                )
            })
            .collect();
        ui.label(
            egui::RichText::new(format!("{} plug-ins could not be opened", names.len()))
                .color(TEXT_FAINT),
        )
        .on_hover_text(names.join("\n"));
    }
    picked
}

/// Knob size on a plug-in card.
const KNOB: f32 = 34.0;
const CELL: f32 = 66.0;
/// Knobs shown on a card; the rest are in "All settings".
pub const CARD_KNOBS: usize = 6;

/// The width a plug-in card needs for its knobs.
pub fn card_width(count: usize) -> f32 {
    (count.min(CARD_KNOBS) as f32 * (CELL + 2.0) + 40.0).max(170.0)
}

/// The knobs of a plug-in on its card, then buttons for its window and all its
/// settings. `on` dims the knobs of a switched-off effect.
pub fn card_controls(ui: &mut Ui, studio: &mut Studio, shelf: &mut Shelf, key: u64, on: bool) {
    let params = shelf.params(studio, key);
    if studio.plugin(key).is_none() {
        ui.label(
            egui::RichText::new("Not loaded: this plug-in isn't installed here.").color(TEXT_FAINT),
        );
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for p in params.iter().take(CARD_KNOBS) {
            ui.allocate_ui_with_layout(
                vec2(CELL, KNOB + 26.0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut t = p.value as f32;
                    let color = if on { ACCENT } else { TEXT_FAINT };
                    let r = theme::knob(ui, &mut t, p.default as f32, KNOB, color);
                    if r.changed() {
                        shelf.set(studio, key, p.id, t as f64);
                    }
                    let (text, color) = if r.hovered() || r.dragged() {
                        (p.text.clone(), TEXT)
                    } else {
                        (p.name.clone(), TEXT_DIM)
                    };
                    ui.add(
                        egui::Label::new(egui::RichText::new(text).font(font(10.0)).color(color))
                            .truncate(),
                    );
                },
            );
        }
        if params.is_empty() {
            ui.label(egui::RichText::new("No settings to show here.").color(TEXT_FAINT));
        }
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if theme::icon_button(ui, icons::APP_WINDOW, 26.0, false)
                .on_hover_text("Open the plug-in's own window")
                .clicked()
                && let Err(e) = studio.open_plugin_editor(key)
            {
                studio
                    .load_errors
                    .push(format!("Could not open the plug-in's window: {e}"));
            }
            if theme::icon_button(ui, icons::SETTINGS, 26.0, false)
                .on_hover_text("All settings")
                .clicked()
            {
                shelf.settings_for = Some((key, String::new()));
            }
        });
    });
}

/// The "all settings" window, while open.
pub fn settings_window(ctx: &egui::Context, studio: &mut Studio, shelf: &mut Shelf) {
    let Some((key, mut search)) = shelf.settings_for.take() else {
        return;
    };
    if studio.plugin(key).is_none() {
        return;
    }
    let name = plugin_name(studio, key).unwrap_or_else(|| "Plug-in".into());
    let mut open = true;
    let params = shelf.params(studio, key);
    egui::Window::new(format!("{name} settings"))
        .id(egui::Id::unique(("plugin-settings", key)))
        .open(&mut open)
        .default_size(vec2(380.0, 440.0))
        .collapsible(false)
        .show(ctx, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text("Find a setting")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            let needle = search.to_lowercase();
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("plugin-params")
                    .num_columns(3)
                    .spacing(vec2(10.0, 6.0))
                    .show(ui, |ui| {
                        for p in params
                            .iter()
                            .filter(|p| p.name.to_lowercase().contains(&needle))
                        {
                            ui.label(&p.name);
                            let mut v = p.value;
                            let r = ui.add(
                                egui::Slider::new(&mut v, 0.0..=1.0)
                                    .show_value(false)
                                    .step_by(if p.steps > 0 {
                                        1.0 / p.steps as f64
                                    } else {
                                        0.0
                                    }),
                            );
                            if r.changed() {
                                shelf.set(studio, key, p.id, v);
                            }
                            ui.label(egui::RichText::new(&p.text).color(TEXT_DIM));
                            ui.end_row();
                        }
                    });
            });
        });
    if open {
        shelf.settings_for = Some((key, search));
    }
}

/// The name of the plug-in at `key`, from the song.
fn plugin_name(studio: &Studio, key: u64) -> Option<String> {
    let p = &studio.project;
    if let Some(t) = p.track(key) {
        return Some(t.name.clone());
    }
    p.tracks
        .iter()
        .flat_map(|t| &t.effects)
        .chain(&p.master_effects)
        .filter_map(|e| e.plugin.as_ref())
        .find(|r| r.id == key)
        .map(|r| r.name.clone())
}
