//! The "New Song" dialog: start empty, or from a style with drums, bass, chords and
//! a tune already laid out.

use egui::{Align2, Sense, Stroke, StrokeKind, Ui, vec2};

use super::icons;
use super::theme::{self, ACCENT, SURFACE_2, SURFACE_3, TEXT, TEXT_DIM, TEXT_FAINT, bold, font};
use crate::music::loops::Genre;

pub enum Choice {
    /// One piano track, nothing on it.
    Empty,
    Starter(Genre),
}

fn card(ui: &mut Ui, title: &str, caption: &str, detail: &str, icon: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(196.0, 96.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 10, if resp.hovered() { SURFACE_3 } else { SURFACE_2 });
    if resp.hovered() {
        p.rect_stroke(rect, 10, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    }
    p.text(
        rect.left_top() + vec2(14.0, 22.0),
        Align2::LEFT_CENTER,
        icon,
        theme::icon(16.0),
        ACCENT,
    );
    p.text(
        rect.left_top() + vec2(38.0, 22.0),
        Align2::LEFT_CENTER,
        title,
        bold(14.5),
        TEXT,
    );
    p.text(
        rect.left_top() + vec2(14.0, 50.0),
        Align2::LEFT_CENTER,
        caption,
        font(11.5),
        TEXT_DIM,
    );
    p.text(
        rect.left_top() + vec2(14.0, 74.0),
        Align2::LEFT_CENTER,
        detail,
        font(10.5),
        TEXT_FAINT,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Shows the dialog while `open`. Returns what was picked.
pub fn show(ctx: &egui::Context, open: &mut bool) -> Option<Choice> {
    if !*open {
        return None;
    }
    let mut choice = None;
    let r = egui::Modal::new(egui::Id::unique("new-song"))
        .frame(
            egui::Frame::window(&ctx.global_style())
                .inner_margin(24)
                .corner_radius(12),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("New Song").font(bold(18.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(ui, icons::X, 28.0, false)
                        .on_hover_text("Cancel")
                        .clicked()
                    {
                        *open = false;
                    }
                });
            });
            ui.label(
                egui::RichText::new(
                    "Start from a style and Oxbeat lays out eight bars of drums, bass, chords and a tune. Change anything you like.",
                )
                .color(TEXT_DIM),
            );
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            let mut items: Vec<Option<Genre>> = vec![None];
            items.extend(Genre::ALL.map(Some));
            for row in items.chunks(3) {
                ui.horizontal(|ui| {
                    for item in row {
                        let picked = match item {
                            None => card(
                                ui,
                                "Empty",
                                "A piano track, ready to play",
                                "Start from scratch",
                                icons::FILE_PLUS,
                            ),
                            Some(g) => card(
                                ui,
                                g.name(),
                                g.caption(),
                                &format!("{:.0} BPM · {}", g.tempo(), g.key().name()),
                                icons::WAND,
                            ),
                        };
                        if picked {
                            choice = Some(match item {
                                None => Choice::Empty,
                                Some(g) => Choice::Starter(*g),
                            });
                        }
                    }
                });
            }
        });
    if r.should_close() || choice.is_some() {
        *open = false;
    }
    choice
}
