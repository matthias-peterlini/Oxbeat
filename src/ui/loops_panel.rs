//! Bottom panel: the loop library. Pick a style, click a part, and it lands on the
//! song at the playhead, already in the song's key.

use egui::{Align2, Sense, Stroke, StrokeKind, Ui, vec2};

use super::icons;
use super::studio::Studio;
use super::theme::{self, ACCENT, SURFACE_2, SURFACE_3, TEXT, TEXT_DIM, bold, font};
use crate::music::loops::{Genre, Loop, Part};

const CARD: egui::Vec2 = vec2(156.0, 58.0);

fn part_icon(part: Part) -> &'static str {
    match part {
        Part::Beat | Part::BusyBeat | Part::BeatFill => icons::DRUM,
        Part::Bass => icons::AUDIO_LINES,
        Part::Chords => icons::PIANO,
        Part::Arp | Part::Melody => icons::SPARKLES,
    }
}

fn part_caption(part: Part) -> &'static str {
    match part {
        Part::Beat => "The main groove",
        Part::BusyBeat => "More energy, for a chorus",
        Part::BeatFill => "Ends with a drum fill",
        Part::Bass => "Follows the chords",
        Part::Chords => "Four chords, one per bar",
        Part::Arp => "Chord notes, one by one",
        Part::Melody => "A tune to start from",
    }
}

/// A card for one loop. True when clicked.
fn card(ui: &mut Ui, part: Part) -> bool {
    let (rect, resp) = ui.allocate_exact_size(CARD, Sense::click());
    let p = ui.painter();
    let fill = if resp.hovered() { SURFACE_3 } else { SURFACE_2 };
    p.rect_filled(rect, 8, fill);
    if resp.hovered() {
        p.rect_stroke(rect, 8, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    }
    let color = if part.is_drums() {
        theme::track_color(1)
    } else {
        theme::track_color(0)
    };
    p.text(
        rect.left_top() + vec2(12.0, 17.0),
        Align2::LEFT_CENTER,
        part_icon(part),
        theme::icon(14.0),
        color,
    );
    p.text(
        rect.left_top() + vec2(32.0, 17.0),
        Align2::LEFT_CENTER,
        part.name(),
        bold(13.0),
        TEXT,
    );
    p.text(
        rect.left_top() + vec2(12.0, 40.0),
        Align2::LEFT_CENTER,
        part_caption(part),
        font(10.5),
        TEXT_DIM,
    );
    if resp.hovered() {
        p.text(
            rect.right_top() + vec2(-10.0, 17.0),
            Align2::RIGHT_CENTER,
            icons::PLUS,
            theme::icon(13.0),
            ACCENT,
        );
    }
    resp.on_hover_text("Add 4 bars at the playhead")
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub fn show(ui: &mut Ui, studio: &mut Studio, genre: &mut Genre, essentials: bool) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(icons::LOOPS)
                .font(theme::icon(16.0))
                .color(ACCENT),
        );
        ui.label(egui::RichText::new("Loops").font(bold(13.5)));
        theme::vsep(ui, 14.0);
        ui.label(
            egui::RichText::new(format!(
                "Every loop is written for this song: {} at {:.0} BPM. Click one to add it at the playhead.",
                studio.project.key, studio.project.tempo_bpm
            ))
            .color(TEXT_DIM),
        );
    });
    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        // Styles down the left.
        egui::Grid::new("loop-genres")
            .spacing(vec2(4.0, 4.0))
            .show(ui, |ui| {
                for (i, g) in Genre::ALL.into_iter().enumerate() {
                    let r = ui
                        .add(
                            egui::Button::selectable(
                                *genre == g,
                                egui::RichText::new(g.name()).font(font(13.0)),
                            )
                            .min_size(vec2(92.0, 26.0)),
                        )
                        .on_hover_text(g.caption());
                    if r.clicked() {
                        *genre = g;
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        theme::vsep(ui, CARD.y * 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let mut picked = None;
            for row in [&Part::ALL[..3], &Part::ALL[3..]] {
                ui.horizontal(|ui| {
                    for part in row {
                        if card(ui, *part) {
                            picked = Some(*part);
                        }
                    }
                });
            }
            if let Some(part) = picked {
                studio.add_loop(
                    Loop {
                        genre: *genre,
                        part,
                    },
                    essentials,
                );
            }
        });
    });
}
