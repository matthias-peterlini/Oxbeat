//! The arrangement: ruler, track headers and clip lanes.

use egui::{Align2, Color32, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::icons;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::studio::{Studio, Waveform};
use super::theme::{
    self, ACCENT, BG, BORDER, MUTE, RECORD, SURFACE, SURFACE_2, TEXT, TEXT_DIM, TEXT_FAINT, bold,
    font, track_color,
};
use crate::project::edit::{MIN_LENGTH, snap};
use crate::project::{Track, TrackKind};

const ROW_HEIGHT: f32 = 64.0;
const HEADER_WIDTH: f32 = 230.0;
const RULER_HEIGHT: f32 = 28.0;
/// Horizontal zoom: pixels per beat, changed with Ctrl + scroll or the zoom buttons.
static ZOOM: AtomicU32 = AtomicU32::new(30.0f32.to_bits());
const MIN_ZOOM: f32 = 8.0;
const MAX_ZOOM: f32 = 160.0;

fn ppb() -> f32 {
    f32::from_bits(ZOOM.load(Ordering::Relaxed))
}

fn set_zoom(px_per_beat: f32) {
    ZOOM.store(
        px_per_beat.clamp(MIN_ZOOM, MAX_ZOOM).to_bits(),
        Ordering::Relaxed,
    );
}
const MIN_BARS: f64 = 32.0;
const MONITOR: Color32 = Color32::from_rgb(0x34, 0xc3, 0x8f);
/// Clips move and stretch in whole beats; holding Shift allows sixteenths.
const COARSE_GRID: f64 = 1.0;
const FINE_GRID: f64 = 0.25;
/// Width of the strip at a clip's right edge that stretches it.
const TRIM_HANDLE: f32 = 7.0;
/// The loop range sits in the top of the ruler.
const LOOP_BAND_HEIGHT: f32 = 8.0;
const LOOP_COLOR: Color32 = Color32::from_rgb(0xf5, 0x9e, 0x0b);
/// Length of a clip made by double-clicking an empty lane.
const NEW_CLIP_BEATS: f64 = 8.0;

/// What the user asked for while the tracks were being drawn; carried out afterwards.
#[derive(Default)]
struct Requests {
    select_track: Option<u64>,
    select_clip: Option<u64>,
    deselect_clip: bool,
    /// Open this clip in the note editor.
    edit: Option<u64>,
    delete: Option<u64>,
    duplicate: Option<u64>,
    split: Option<u64>,
    quantize: Option<u64>,
    /// Make an empty clip on (track, starting at beat).
    new_clip: Option<(u64, f64)>,
    delete_track: Option<u64>,
    duplicate_track: Option<u64>,
    /// (track, -1 up / 1 down)
    move_track: Option<(u64, i32)>,
    rename: Option<u64>,
    copy: Option<u64>,
    /// Paste on this track.
    paste: Option<u64>,
}

fn kind_icon(kind: &TrackKind) -> &'static str {
    match kind {
        TrackKind::Instrument { .. } => icons::PIANO,
        TrackKind::Audio => icons::MIC,
        TrackKind::Drums { .. } => icons::DRUM,
    }
}

/// Subtitle under the track name: the sound it plays, or "Voice".
fn kind_label(track: &Track) -> String {
    match track.sound() {
        Some(s) if crate::plugins::is_plugin_sound(s) => "VST3 plug-in".into(),
        Some(s) => crate::music::starter::known_name(s)
            .map_or_else(|| crate::project::display_name(s), str::to_string),
        None => "Voice".into(),
    }
}

/// Draws the arrangement. Returns true when a clip should open in the note editor.
pub fn show(ui: &mut Ui, studio: &mut Studio, browser: &mut super::sound_browser::Browser) -> bool {
    if studio.project.tracks.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("Click “Add Track” to start making music")
                    .font(font(15.0))
                    .color(TEXT_DIM),
            );
        });
        return false;
    }
    let mut open_editor = false;
    let end_beat = studio
        .project
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .map(|c| c.start_beat + c.length_beats)
        .fold(MIN_BARS * 4.0, f64::max)
        .max(studio.position + 16.0);
    let lane_width = (end_beat as f32) * ppb();
    let rows = studio.project.tracks.len() as f32;

    // Ctrl + scroll (or a pinch) zooms the arrangement.
    if ui.rect_contains_pointer(ui.max_rect()) {
        let zoom = ui.input(|i| i.zoom_delta());
        if zoom != 1.0 {
            set_zoom(ppb() * zoom);
        }
    }
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let visible_h = ui.available_height();
            let total = vec2(
                HEADER_WIDTH + lane_width,
                (RULER_HEIGHT + ROW_HEIGHT * rows).max(visible_h),
            );
            let (area, _) = ui.allocate_exact_size(total, Sense::hover());
            let lane_x = area.left() + HEADER_WIDTH;
            let lanes = Rect::from_min_max(pos2(lane_x, area.top() + RULER_HEIGHT), area.max);

            grid(ui, lanes);
            ruler(
                ui,
                studio,
                Rect::from_min_size(pos2(lane_x, area.top()), vec2(lane_width, RULER_HEIGHT)),
            );
            // Header column background + ruler corner.
            ui.painter().rect_filled(
                Rect::from_min_size(area.min, vec2(HEADER_WIDTH, total.y)),
                0,
                SURFACE,
            );
            ui.painter().line_segment(
                [pos2(lane_x, area.top()), pos2(lane_x, area.bottom())],
                Stroke::new(1.0, BORDER),
            );
            // Zoom buttons in the corner above the track names.
            let corner = Rect::from_min_size(
                pos2(lane_x - 70.0, area.top() + 2.0),
                vec2(64.0, RULER_HEIGHT - 4.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if theme::icon_button(ui, icons::ZOOM_OUT, 24.0, false)
                        .on_hover_text("Zoom out  (Ctrl + scroll)")
                        .clicked()
                    {
                        set_zoom(ppb() / 1.4);
                    }
                    if theme::icon_button(ui, icons::ZOOM_IN, 24.0, false)
                        .on_hover_text("Zoom in  (Ctrl + scroll)")
                        .clicked()
                    {
                        set_zoom(ppb() * 1.4);
                    }
                });
            });

            let selected = studio.selected();
            let tempo = studio.project.tempo_bpm;
            let mut changed = false;
            let mut req = Requests::default();
            let mut pick_sound = None;
            let selected_clip = studio.selected_clip;
            let has_clipboard = studio.has_clipboard();
            let rename_id = ui.scope_id().with("renaming");
            let renaming: Option<u64> = ui.data(|d| d.get_temp(rename_id)).flatten();
            for (i, track) in studio.project.tracks.iter_mut().enumerate() {
                let top = area.top() + RULER_HEIGHT + i as f32 * ROW_HEIGHT;
                let row = Rect::from_min_size(pos2(area.left(), top), vec2(total.x, ROW_HEIGHT));
                let color = track_color(i);
                let is_sel = track.id == selected;
                let resp = ui.interact(row, ui.scope_id().with(("row", track.id)), Sense::click());
                if resp.clicked() {
                    req.select_track = Some(track.id);
                    req.deselect_clip = true;
                }
                if resp.double_clicked()
                    && !track.is_audio()
                    && let Some(p) = resp.interact_pointer_pos()
                    && p.x > lane_x
                {
                    let beat = ((p.x - lane_x) / ppb()) as f64;
                    req.new_clip = Some((track.id, (beat / 4.0).floor() * 4.0));
                }
                let track_id = track.id;
                resp.context_menu(|ui| {
                    let item = |ui: &mut Ui, icon: &str, label: &str| {
                        let clicked = ui
                            .add(
                                egui::Button::new(theme::icon_text(icon, label, 13.0, TEXT))
                                    .min_size(vec2(180.0, 26.0)),
                            )
                            .clicked();
                        if clicked {
                            ui.close();
                        }
                        clicked
                    };
                    if item(ui, icons::PENCIL, "Rename") {
                        req.rename = Some(track_id);
                    }
                    if item(ui, icons::COPY, "Duplicate track") {
                        req.duplicate_track = Some(track_id);
                    }
                    if has_clipboard && item(ui, icons::PASTE, "Paste at playhead") {
                        req.paste = Some(track_id);
                    }
                    if item(ui, icons::ARROW_UP, "Move up") {
                        req.move_track = Some((track_id, -1));
                    }
                    if item(ui, icons::ARROW_DOWN, "Move down") {
                        req.move_track = Some((track_id, 1));
                    }
                    ui.separator();
                    if item(ui, icons::TRASH, "Delete track") {
                        req.delete_track = Some(track_id);
                    }
                });
                if is_sel {
                    ui.painter().rect_filled(
                        Rect::from_min_max(pos2(lane_x, row.top()), row.max),
                        0,
                        Color32::from_white_alpha(6),
                    );
                }
                ui.painter().line_segment(
                    [row.left_bottom(), row.right_bottom()],
                    Stroke::new(1.0, BORDER),
                );
                let header = Rect::from_min_size(row.min, vec2(HEADER_WIDTH, ROW_HEIGHT));
                changed |= track_header(ui, track, header, color, is_sel, &mut pick_sound);
                if renaming == Some(track.id) {
                    let field = Rect::from_min_size(
                        header.min + vec2(62.0, 12.0),
                        vec2(HEADER_WIDTH - 150.0, 22.0),
                    );
                    let mut name = track.name.clone();
                    let r = ui.put(
                        field,
                        egui::TextEdit::singleline(&mut name).font(bold(13.0)),
                    );
                    r.request_focus();
                    if name != track.name && !name.trim().is_empty() {
                        track.name = name;
                        changed = true;
                    }
                    if r.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        ui.data_mut(|d| d.insert_temp::<Option<u64>>(rename_id, None));
                    }
                }
                changed |= clips(
                    ui,
                    track,
                    lane_x,
                    row,
                    color,
                    &studio.waveforms,
                    tempo,
                    selected_clip,
                    &mut req,
                );
                if let Some((rec_track, from)) = studio.recording_from
                    && rec_track == track.id
                    && studio.recording
                {
                    let x0 = lane_x + from as f32 * ppb();
                    let x1 = lane_x + (studio.position.max(from)) as f32 * ppb();
                    let r = Rect::from_min_max(
                        pos2(x0 + 1.0, row.top() + 6.0),
                        pos2(x1.max(x0 + 3.0), row.bottom() - 6.0),
                    );
                    let p = ui.painter_at(Rect::from_min_max(pos2(lane_x, row.top()), row.max));
                    p.rect_filled(r, 6, RECORD.gamma_multiply(0.28));
                    p.rect_stroke(r, 6, Stroke::new(1.0, RECORD), StrokeKind::Inside);
                }
            }
            if let Some(id) = req.select_track {
                studio.select(id);
            }
            if req.deselect_clip {
                studio.selected_clip = None;
            }
            if let Some(id) = req.select_clip {
                studio.select_clip(id);
            }
            if let Some((track, beat)) = req.new_clip
                && let Some(id) = studio.project.add_empty_clip(track, beat, NEW_CLIP_BEATS)
            {
                changed = true;
                req.edit = Some(id);
            }
            if let Some(id) = req.edit {
                studio.select_clip(id);
                open_editor = true;
            }
            for (id, action) in [
                (
                    req.duplicate,
                    Studio::duplicate_selected_clip as fn(&mut Studio),
                ),
                (req.split, Studio::split_selected_clip),
                (req.delete, Studio::delete_selected_clip),
            ] {
                if let Some(id) = id {
                    studio.select_clip(id);
                    action(studio);
                }
            }
            if let Some(id) = req.quantize
                && let Some(clip) = studio.project.clip_mut(id)
            {
                clip.quantize(FINE_GRID);
                changed = true;
            }
            if let Some(id) = req.delete_track {
                studio.delete_track(id);
            }
            if let Some(id) = req.rename {
                ui.data_mut(|d| d.insert_temp(rename_id, Some(id)));
            }
            if let Some(id) = req.duplicate_track {
                studio.duplicate_track(id);
            }
            if let Some((id, by)) = req.move_track {
                studio.move_track(id, by);
            }
            if let Some(id) = req.copy {
                studio.select_clip(id);
                studio.copy_selected_clip();
            }
            if let Some(id) = req.paste {
                studio.select(id);
                if let Err(e) = studio.paste() {
                    studio.load_errors.push(e);
                }
            }
            if let Some((id, drums)) = pick_sound {
                studio.select(id);
                browser.open_for_track(id, drums);
            }
            if changed {
                studio.sync();
            }

            // Playhead
            let x = lane_x + studio.position as f32 * ppb();
            ui.painter().line_segment(
                [pos2(x, area.top() + RULER_HEIGHT), pos2(x, area.bottom())],
                Stroke::new(1.5, TEXT),
            );
            let t = area.top() + RULER_HEIGHT;
            ui.painter().add(Shape::convex_polygon(
                vec![pos2(x - 6.0, t - 10.0), pos2(x + 6.0, t - 10.0), pos2(x, t)],
                TEXT,
                Stroke::NONE,
            ));
            if studio.playing {
                ui.scroll_to_rect(
                    Rect::from_center_size(pos2(x, area.top()), vec2(240.0, 1.0)),
                    None,
                );
            }
        });
    open_editor
}

fn grid(ui: &Ui, lanes: Rect) {
    let p = ui.painter_at(lanes);
    p.rect_filled(lanes, 0, BG);
    let beats = (lanes.width() / ppb()) as usize;
    for b in 0..=beats {
        let x = lanes.left() + b as f32 * ppb();
        if b % 8 == 4 {
            // Shade every other bar very slightly.
            p.rect_filled(
                Rect::from_min_size(pos2(x, lanes.top()), vec2(ppb() * 4.0, lanes.height())),
                0,
                Color32::from_white_alpha(3),
            );
        }
        let alpha = if b % 4 == 0 { 14 } else { 5 };
        p.line_segment(
            [pos2(x, lanes.top()), pos2(x, lanes.bottom())],
            Stroke::new(1.0, Color32::from_white_alpha(alpha)),
        );
    }
}

/// The loop range on the ruler: drag it to move it, drag an end to resize it.
fn loop_band(ui: &mut Ui, studio: &mut Studio, ruler: Rect) {
    let (from, to) = studio.loop_region;
    let x = |beat: f64| ruler.left() + beat as f32 * ppb();
    let band = Rect::from_min_max(
        pos2(x(from), ruler.top() + 1.0),
        pos2(x(to), ruler.top() + LOOP_BAND_HEIGHT),
    );
    let id = ui.scope_id().with("loop");
    let beat_at = |p: egui::Pos2| ((p.x - ruler.left()) / ppb()) as f64;
    let body = ui
        .interact(band, id, Sense::drag())
        .on_hover_cursor(egui::CursorIcon::Grab);
    let grip =
        |at: f32| Rect::from_min_max(pos2(at - 5.0, band.top()), pos2(at + 5.0, band.bottom()));
    let left = ui
        .interact(grip(band.left()), id.with("from"), Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let right = ui
        .interact(grip(band.right()), id.with("to"), Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    if body.drag_started()
        && let Some(p) = body.interact_pointer_pos()
    {
        ui.data_mut(|d| d.insert_temp(id, beat_at(p) - from));
    }
    if body.dragged()
        && let Some(p) = body.interact_pointer_pos()
    {
        let grab = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(0.0);
        let start = snap(beat_at(p) - grab, COARSE_GRID).max(0.0);
        studio.set_loop_region(start, start + (to - from));
    } else if left.dragged()
        && let Some(p) = left.interact_pointer_pos()
    {
        let start = snap(beat_at(p), COARSE_GRID).clamp(0.0, to - 1.0);
        studio.set_loop_region(start, to);
    } else if right.dragged()
        && let Some(p) = right.interact_pointer_pos()
    {
        studio.set_loop_region(from, snap(beat_at(p), COARSE_GRID));
    }
    let painter = ui.painter_at(ruler);
    painter.rect_filled(band, 3, LOOP_COLOR.gamma_multiply(0.85));
    for edge in [band.left() + 3.0, band.right() - 3.0] {
        painter.line_segment(
            [
                pos2(edge, band.top() + 2.0),
                pos2(edge, band.bottom() - 2.0),
            ],
            Stroke::new(1.0, BG),
        );
    }
}

fn ruler(ui: &mut Ui, studio: &mut Studio, rect: Rect) {
    let resp = ui.interact(rect, ui.scope_id().with("ruler"), Sense::click_and_drag());
    if (resp.clicked() || resp.dragged())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let beat = ((p.x - rect.left()) / ppb()).max(0.0) as f64;
        studio.locate(beat.floor());
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0, SURFACE);
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, BORDER),
    );
    let beats = (rect.width() / ppb()) as usize;
    for b in 0..=beats {
        let x = rect.left() + b as f32 * ppb();
        let bar = b % 4 == 0;
        let h = if bar { 9.0 } else { 4.0 };
        painter.line_segment(
            [pos2(x, rect.bottom() - h), pos2(x, rect.bottom())],
            Stroke::new(1.0, if bar { TEXT_FAINT } else { BORDER }),
        );
        if bar {
            painter.text(
                pos2(x + 5.0, rect.top() + 15.0),
                Align2::LEFT_CENTER,
                b / 4 + 1,
                font(11.0),
                TEXT_DIM,
            );
        }
    }
    if studio.loop_on {
        loop_band(ui, studio, rect);
    }
}

/// Returns true when the track's mix settings changed.
fn track_header(
    ui: &mut Ui,
    track: &mut Track,
    rect: Rect,
    color: Color32,
    selected: bool,
    pick_sound: &mut Option<(u64, bool)>,
) -> bool {
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 0, SURFACE_2);
    }
    // Color tab
    p.rect_filled(
        Rect::from_min_size(rect.min, vec2(4.0, rect.height())),
        0,
        if selected {
            color
        } else {
            color.gamma_multiply(0.6)
        },
    );
    // Icon tile: click to change the sound.
    let tile = Rect::from_min_size(rect.min + vec2(16.0, 14.0), vec2(36.0, 36.0));
    let tile_resp = ui.interact(tile, ui.scope_id().with(("tile", track.id)), Sense::click());
    if track.sound().is_some()
        && tile_resp
            .on_hover_text("Change sound")
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        *pick_sound = Some((track.id, track.is_drums()));
    }
    let p = ui.painter();
    p.rect_filled(tile, 8, color.gamma_multiply(0.18));
    p.text(
        tile.center(),
        Align2::CENTER_CENTER,
        kind_icon(&track.kind),
        theme::icon(17.0),
        color,
    );
    // Name + subtitle
    let x = tile.right() + 12.0;
    let voice = track.is_audio();
    // Long names stop short of the buttons on the right.
    let room = rect.right() - if voice { 104.0 } else { 76.0 } - x - 6.0;
    for (text, font_id, y, color) in [
        (track.name.clone(), bold(13.5), 22.0, TEXT),
        (kind_label(track), font(11.5), 41.0, TEXT_DIM),
    ] {
        let mut job = egui::text::LayoutJob::simple_singleline(text, font_id, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(10.0));
        let galley = p.layout_job(job);
        p.galley(
            pos2(x, rect.top() + y - galley.size().y / 2.0),
            galley,
            color,
        );
    }

    // Mute / solo / volume on the right.
    let mut changed = false;
    let controls = Rect::from_min_max(
        pos2(
            rect.right() - if voice { 104.0 } else { 76.0 },
            rect.top() + 11.0,
        ),
        pos2(rect.right() - 12.0, rect.bottom() - 10.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(controls), |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        ui.horizontal(|ui| {
            if voice {
                changed |= theme::icon_chip(ui, icons::HEADPHONES, &mut track.monitor, MONITOR)
                    .on_hover_text("Hear yourself while this track is selected (use headphones)")
                    .clicked();
            }
            changed |= theme::toggle_chip(ui, "M", &mut track.mute, MUTE)
                .on_hover_text("Mute")
                .clicked();
            changed |= theme::toggle_chip(ui, "S", &mut track.solo, ACCENT)
                .on_hover_text("Solo")
                .clicked();
        });
        ui.spacing_mut().slider_width = if voice { 92.0 } else { 64.0 };
        ui.spacing_mut().interact_size.y = 14.0;
        changed |= ui
            .add(egui::Slider::new(&mut track.volume, 0.0..=1.5).show_value(false))
            .on_hover_text(format!("Volume {:.0}%", track.volume * 100.0))
            .changed();
    });
    changed
}

/// Draws a track's clips and lets them be picked, moved, stretched and edited.
/// Returns true when a clip changed.
#[allow(clippy::too_many_arguments)]
fn clips(
    ui: &mut Ui,
    track: &mut Track,
    lane_x: f32,
    row: Rect,
    color: Color32,
    waveforms: &HashMap<u64, Arc<Waveform>>,
    tempo: f64,
    selected: Option<u64>,
    req: &mut Requests,
) -> bool {
    let lane = Rect::from_min_max(pos2(lane_x, row.top()), row.max);
    let dim = if track.mute { 0.35 } else { 1.0 };
    let grid = if ui.input(|i| i.modifiers.shift) {
        FINE_GRID
    } else {
        COARSE_GRID
    };
    let beat_at = |x: f32| ((x - lane_x) / ppb()) as f64;
    let mut changed = false;
    for clip in &mut track.clips {
        let x0 = lane_x + clip.start_beat as f32 * ppb();
        let r = Rect::from_min_size(
            pos2(x0 + 1.0, row.top() + 6.0),
            vec2(
                (clip.length_beats as f32 * ppb() - 2.0).max(2.0),
                ROW_HEIGHT - 12.0,
            ),
        );
        let id = ui.scope_id().with(("clip", clip.id));
        let body = ui.interact(r, id, Sense::click_and_drag());
        let handle = Rect::from_min_max(pos2(r.right() - TRIM_HANDLE, r.top()), r.max);
        let edge = ui
            .interact(handle, id.with("edge"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);

        if body.clicked() || body.drag_started() || edge.drag_started() {
            req.select_clip = Some(clip.id);
        }
        if body.double_clicked() && !clip.is_audio() {
            req.edit = Some(clip.id);
        }
        if body.drag_started()
            && let Some(p) = body.interact_pointer_pos()
        {
            // Remember where on the clip it was grabbed.
            let grab = beat_at(p.x) - clip.start_beat;
            ui.data_mut(|d| d.insert_temp(id, grab));
        }
        if body.dragged()
            && let Some(p) = body.interact_pointer_pos()
        {
            let grab = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(0.0);
            let start = snap(beat_at(p.x) - grab, grid).max(0.0);
            if start != clip.start_beat {
                clip.start_beat = start;
                changed = true;
            }
        }
        if edge.dragged()
            && let Some(p) = edge.interact_pointer_pos()
        {
            let end = snap(beat_at(p.x), grid);
            let length = (end - clip.start_beat).max(grid.max(MIN_LENGTH));
            if length != clip.length_beats {
                clip.length_beats = length;
                changed = true;
            }
        }
        let (clip_id, is_audio) = (clip.id, clip.is_audio());
        body.context_menu(|ui| {
            let item = |ui: &mut Ui, label: &str, shortcut: &str| {
                let clicked = ui
                    .add(
                        egui::Button::new(label)
                            .shortcut_text(shortcut)
                            .min_size(vec2(190.0, 26.0)),
                    )
                    .clicked();
                if clicked {
                    ui.close();
                }
                clicked
            };
            if !is_audio && item(ui, "Edit notes", "Double-click") {
                req.edit = Some(clip_id);
            }
            if item(ui, "Copy", "Ctrl+C") {
                req.copy = Some(clip_id);
            }
            if item(ui, "Duplicate", "Ctrl+D") {
                req.duplicate = Some(clip_id);
            }
            if item(ui, "Split at playhead", "Ctrl+T") {
                req.split = Some(clip_id);
            }
            if !is_audio && item(ui, "Quantize", "") {
                req.quantize = Some(clip_id);
            }
            ui.separator();
            if item(ui, "Delete", "Del") {
                req.delete = Some(clip_id);
            }
        });

        let painter = ui.painter_at(lane);
        let is_selected = selected == Some(clip.id);
        painter.rect_filled(
            r,
            6,
            color.gamma_multiply(if is_selected { 0.34 } else { 0.22 } * dim),
        );
        let stroke = if is_selected {
            Stroke::new(1.5, TEXT)
        } else {
            Stroke::new(1.0, color.gamma_multiply(0.7 * dim))
        };
        painter.rect_stroke(r, 6, stroke, StrokeKind::Inside);
        if clip.is_audio() {
            if let Some(wave) = waveforms.get(&clip.id) {
                let clipped = painter.with_clip_rect(r.intersect(lane));
                draw_waveform(
                    &clipped,
                    wave,
                    r,
                    clip.audio_offset,
                    tempo,
                    color.gamma_multiply(dim),
                );
            }
            continue;
        }
        // Note preview.
        let (lo, hi) = clip.notes.iter().fold((127u8, 0u8), |(lo, hi), n| {
            (lo.min(n.pitch), hi.max(n.pitch))
        });
        let span = (hi.saturating_sub(lo)).max(12) as f32;
        let inner = r.shrink2(vec2(4.0, 8.0));
        let notes = painter.with_clip_rect(r.intersect(lane));
        for n in &clip.notes {
            let y = inner.bottom() - (n.pitch.saturating_sub(lo)) as f32 / span * inner.height();
            let x = inner.left() + n.start_beat as f32 * ppb();
            let w = (n.length_beats as f32 * ppb()).max(3.0);
            notes.rect_filled(
                Rect::from_min_size(pos2(x, y - 1.5), vec2(w, 3.0)),
                1,
                color.gamma_multiply(dim),
            );
        }
    }
    changed
}

/// One vertical line per pixel, as tall as the loudest moment it covers.
fn draw_waveform(
    painter: &egui::Painter,
    wave: &Waveform,
    r: Rect,
    offset_seconds: f64,
    tempo: f64,
    color: Color32,
) {
    let visible = r.intersect(painter.clip_rect());
    if visible.width() <= 0.0 {
        return;
    }
    let seconds_per_px = 60.0 / tempo.max(1.0) / ppb() as f64;
    let mid = r.center().y;
    let half = r.height() / 2.0 - 5.0;
    let mut x = visible.left().floor();
    while x < visible.right() {
        let t = offset_seconds + (x - r.left()).max(0.0) as f64 * seconds_per_px;
        let h = (wave.peak_between(t, t + seconds_per_px) * half).max(0.5);
        painter.line_segment(
            [pos2(x, mid - h), pos2(x, mid + h)],
            Stroke::new(1.0, color),
        );
        x += 1.0;
    }
}
