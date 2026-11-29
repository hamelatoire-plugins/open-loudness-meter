use crate::meter::STEPS_PER_SECOND;
use crate::{LoudnessParams, Shared, Units, GAIN_RANGE_DB, HISTORY_LEN};
use nice_plug::{context::gui::GuiContext, editor::dpi::LogicalSize, prelude::*};
use nice_plug_egui::{
    create_egui_editor, EguiEditor, EguiEditorState, EguiNiceSettings, NiceEguiApp, RepaintNotifier,
};
use egui::{
    self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const BG: Color32 = Color32::from_rgb(16, 19, 24);
const PANEL: Color32 = Color32::from_rgb(25, 30, 38);
const TRACK: Color32 = Color32::from_rgb(36, 43, 54);
const GRID: Color32 = Color32::from_rgb(44, 52, 64);
const TEXT: Color32 = Color32::from_rgb(214, 222, 232);
const MUTED: Color32 = Color32::from_rgb(128, 140, 156);
const BLUE: Color32 = Color32::from_rgb(74, 160, 214);
const GREEN: Color32 = Color32::from_rgb(88, 204, 120);
const AMBER: Color32 = Color32::from_rgb(240, 170, 60);
const RED: Color32 = Color32::from_rgb(236, 84, 76);
const PEAK: Color32 = Color32::from_rgb(150, 166, 186);

/// Loudness within this many LU of the target counts as on target.
const ON_TARGET_LU: f32 = 1.0;
/// True peaks above this many dBTP are flagged, after EBU R128's -1 dBTP ceiling.
const TRUE_PEAK_CEILING: f32 = -1.0;
/// How fast the peak bars fall, in dB per second.
const PEAK_FALL_DB: f32 = 24.0;
/// The bottom of the peak scale in dBFS.
const PEAK_FLOOR: f32 = -60.0;

/// Common delivery targets.
const PRESETS: &[(&str, f32)] = &[
    ("Streaming (-14)", -14.0),
    ("Apple Music (-16)", -16.0),
    ("Podcast (-16)", -16.0),
    ("EBU R128 (-23)", -23.0),
    ("ATSC A/85 (-24)", -24.0),
    ("Club / loud (-9)", -9.0),
];

const SPANS: &[(&str, usize)] = &[("30 s", 30), ("1 min", 60), ("2 min", 120), ("5 min", 300)];

struct View {
    peak_db: [f32; 2],
    true_peak_db: [f32; 2],
    /// The point the graph stops at while paused.
    paused_at: Option<usize>,
    span: usize,
}

impl Default for View {
    fn default() -> Self {
        Self {
            peak_db: [f32::NEG_INFINITY; 2],
            true_peak_db: [f32::NEG_INFINITY; 2],
            paused_at: None,
            span: 1,
        }
    }
}

/// What the editor shows this frame.
struct Readings {
    target: f32,
    scale: (f32, f32),
    units: Units,
    channels: usize,
    momentary: f32,
    short_term: f32,
    integrated: f32,
    momentary_max: f32,
    short_term_max: f32,
    range: Option<(f32, f32)>,
    max_peak: [f32; 2],
    max_true_peak: [f32; 2],
}

impl Readings {
    fn loudness_text(&self, lufs: f32) -> String {
        if !lufs.is_finite() {
            return "–".to_owned();
        }
        match self.units {
            Units::Relative => format!("{:+.1} LU", lufs - self.target),
            Units::Absolute => format!("{lufs:.1} LUFS"),
        }
    }
}

fn amp_to_db(amp: f32) -> f32 {
    if amp > 0.0 {
        20.0 * amp.log10()
    } else {
        f32::NEG_INFINITY
    }
}

fn db_text(db: f32, unit: &str) -> String {
    if db.is_finite() {
        format!("{db:.1} {unit}")
    } else {
        format!("–∞ {unit}")
    }
}

fn loudness_color(lu: f32) -> Color32 {
    if lu > ON_TARGET_LU {
        AMBER
    } else if lu >= -ON_TARGET_LU {
        GREEN
    } else {
        BLUE
    }
}

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(980.0, 600.0);

pub type Editor = EguiEditor<LoudnessEditor>;

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(WINDOW_SIZE, 1.0)
}

pub fn create(
    editor_state: Arc<EguiEditorState>,
    params: Arc<LoudnessParams>,
    shared: Arc<Shared>,
) -> Option<Editor> {
    create_egui_editor(
        editor_state,
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_resize_hint(ResizeHint::non_resizable()),
        LoudnessEditor {
            params,
            shared,
            gui: None,
            view: View::default(),
        },
    )
}

pub struct LoudnessEditor {
    params: Arc<LoudnessParams>,
    shared: Arc<Shared>,
    /// Only set while the window is open.
    gui: Option<GuiContext>,
    view: View,
}

impl NiceEguiApp for LoudnessEditor {
    fn build(
        &mut self,
        ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.override_text_color = Some(TEXT);
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 4.0);
        ctx.set_global_style(style);
        self.gui = Some(gui);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        let setter = &gui.param_setter();
        let (params, shared, view) = (&*self.params, &*self.shared, &mut self.view);

        ui.ctx().request_repaint();
        let dt = ui.input(|i| i.stable_dt).min(0.1);

        let load = |a: &AtomicF32| a.load(Ordering::Relaxed);
        let range_low = load(&shared.range_low);
        let range_high = load(&shared.range_high);
        let readings = Readings {
            target: params.target.value(),
            scale: params.scale.value().range(),
            units: params.units.value(),
            channels: shared.channels.load(Ordering::Relaxed),
            momentary: load(&shared.momentary),
            short_term: load(&shared.short_term),
            integrated: load(&shared.integrated),
            momentary_max: load(&shared.momentary_max),
            short_term_max: load(&shared.short_term_max),
            range: (range_low.is_finite() && range_high.is_finite())
                .then_some((range_low, range_high)),
            max_peak: [0, 1].map(|ch| amp_to_db(load(&shared.max_peak[ch]))),
            max_true_peak: [0, 1].map(|ch| amp_to_db(load(&shared.max_true_peak[ch]))),
        };

        // The bars jump up to new peaks and fall back slowly.
        for ch in 0..2 {
            let fall = PEAK_FALL_DB * dt;
            let peak = amp_to_db(shared.recent_peak[ch].swap(0.0, Ordering::Relaxed));
            view.peak_db[ch] = peak.max(view.peak_db[ch] - fall);
            let tp = amp_to_db(shared.recent_true_peak[ch].swap(0.0, Ordering::Relaxed));
            view.true_peak_db[ch] = tp.max(view.true_peak_db[ch] - fall);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(14.0))
            .show(ui, |ui| {
                header(ui, setter, &params, &shared, &readings);
                ui.add_space(10.0);
                let body = ui.available_rect_before_wrap();
                let left = Rect::from_min_size(body.min, Vec2::new(470.0, body.height()));
                let right =
                    Rect::from_min_max(Pos2::new(left.right() + 12.0, body.top()), body.max);
                meters(ui, left, view, &readings);
                graph(ui, right, view, &shared, &readings);
            });
    }
}

fn set_param<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

/// A drag value bound to a float parameter, with the begin and end gestures hosts expect.
fn drag_param(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    range: std::ops::RangeInclusive<f32>,
    speed: f64,
    suffix: &str,
) {
    let mut value = param.value();
    let drag = ui.add(
        egui::DragValue::new(&mut value)
            .range(range)
            .speed(speed)
            .fixed_decimals(1)
            .suffix(suffix),
    );
    if drag.drag_started() {
        setter.begin_set_parameter(param);
    }
    if drag.changed() {
        if !drag.dragged() {
            setter.begin_set_parameter(param);
        }
        setter.set_parameter(param, value);
        if !drag.dragged() {
            setter.end_set_parameter(param);
        }
    }
    if drag.drag_stopped() {
        setter.end_set_parameter(param);
    }
    if drag.double_clicked() {
        set_param(setter, param, param.default_plain_value());
    }
}

fn enum_combo<T: Enum + PartialEq + Copy + 'static>(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &EnumParam<T>,
    id: &str,
    width: f32,
) {
    let current = param.value();
    egui::ComboBox::from_id_salt(id)
        .selected_text(T::variants()[current.to_index()])
        .width(width)
        .show_ui(ui, |ui| {
            for (i, name) in T::variants().iter().enumerate() {
                let option = T::from_index(i);
                if ui.selectable_label(option == current, *name).clicked() {
                    set_param(setter, param, option);
                }
            }
        });
}

fn header(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &LoudnessParams,
    shared: &Shared,
    readings: &Readings,
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Open Loudness Meter")
                .size(20.0)
                .strong(),
        );
        ui.label(
            egui::RichText::new("BS.1770-4 · EBU R128")
                .size(12.0)
                .color(MUTED),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut reset_on_play = params.reset_on_play.value();
            if ui.checkbox(&mut reset_on_play, "Reset on play").changed() {
                set_param(setter, &params.reset_on_play, reset_on_play);
            }
        });
    });
    ui.add_space(6.0);

    egui::Frame::default()
        .fill(PANEL)
        .corner_radius(6.0)
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Target");
                drag_param(ui, setter, &params.target, -36.0..=0.0, 0.1, " LUFS");
                egui::ComboBox::from_id_salt("preset")
                    .selected_text("Presets")
                    .width(130.0)
                    .show_ui(ui, |ui| {
                        for &(name, lufs) in PRESETS {
                            if ui.selectable_label(readings.target == lufs, name).clicked() {
                                set_param(setter, &params.target, lufs);
                            }
                        }
                    });
                ui.add_space(8.0);
                ui.label("Scale");
                enum_combo(ui, setter, &params.scale, "scale", 80.0);
                ui.label("Units");
                enum_combo(ui, setter, &params.units, "units", 60.0);
                ui.add_space(8.0);
                ui.label("Output");
                drag_param(
                    ui,
                    setter,
                    &params.gain,
                    -GAIN_RANGE_DB..=GAIN_RANGE_DB,
                    0.05,
                    " dB",
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_match = readings.integrated.is_finite();
                    let auto = ui
                        .add_enabled(can_match, egui::Button::new("Auto-gain"))
                        .on_hover_text(
                            "Change the output gain so the integrated loudness meets the target, \
                             then start a new measurement",
                        );
                    if auto.clicked() {
                        let gain = (params.gain.value() + readings.target - readings.integrated)
                            .clamp(-GAIN_RANGE_DB, GAIN_RANGE_DB);
                        set_param(setter, &params.gain, (gain * 100.0).round() / 100.0);
                        shared.reset_requested.store(true, Ordering::Relaxed);
                    }
                    if ui.button("Reset").clicked() {
                        shared.reset_requested.store(true, Ordering::Relaxed);
                    }
                });
            });
        });
}

const LABEL_W: f32 = 112.0;
const VALUE_W: f32 = 104.0;

/// Splits a row into its label, bar and value columns.
fn columns(row: Rect) -> (Rect, Rect, Rect) {
    let label = Rect::from_min_size(row.min, Vec2::new(LABEL_W, row.height()));
    let value = Rect::from_min_max(Pos2::new(row.right() - VALUE_W, row.top()), row.max);
    let bar = Rect::from_min_max(
        Pos2::new(label.right(), row.top()),
        Pos2::new(value.left() - 12.0, row.bottom()),
    );
    (label, bar, value)
}

fn fraction(value: f32, (low, high): (f32, f32)) -> f32 {
    if value.is_finite() {
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn fill_bar(painter: &Painter, bar: Rect, amount: f32, color: Color32) {
    painter.rect_filled(bar, 3.0, TRACK);
    if amount > 0.0 {
        let filled = Rect::from_min_size(bar.min, Vec2::new(bar.width() * amount, bar.height()));
        painter.rect_filled(filled, 3.0, color);
    }
}

fn marker(painter: &Painter, bar: Rect, amount: f32, color: Color32) {
    let x = bar.left() + bar.width() * amount;
    painter.line_segment(
        [
            Pos2::new(x, bar.top() - 2.0),
            Pos2::new(x, bar.bottom() + 2.0),
        ],
        Stroke::new(2.0_f32, color),
    );
}

/// The tick labels above a group of bars.
fn scale_ticks(
    painter: &Painter,
    bar: Rect,
    range: (f32, f32),
    ticks: &[f32],
    label: impl Fn(f32) -> String,
) {
    for &t in ticks {
        let x = bar.left() + bar.width() * fraction(t, range);
        painter.text(
            Pos2::new(x, bar.bottom()),
            Align2::CENTER_BOTTOM,
            label(t),
            FontId::proportional(10.5),
            MUTED,
        );
    }
}

fn row_text(
    painter: &Painter,
    label: Rect,
    value: Rect,
    name: &str,
    reading: String,
    color: Color32,
) {
    painter.text(
        label.left_center() + Vec2::new(12.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(15.0),
        TEXT,
    );
    painter.text(
        value.right_center() - Vec2::new(12.0, 0.0),
        Align2::RIGHT_CENTER,
        reading,
        FontId::monospace(15.0),
        color,
    );
}

fn lu_ticks(scale: (f32, f32)) -> Vec<f32> {
    let step = if scale.1 - scale.0 > 30.0 { 6.0 } else { 3.0 };
    let mut ticks = Vec::new();
    let mut t = scale.0;
    while t <= scale.1 + 0.01 {
        ticks.push(t);
        t += step;
    }
    ticks
}

/// The next `height` pixels of the panel, moving `y` down past them.
fn next_row(y: &mut f32, rect: Rect, height: f32) -> Rect {
    let row = Rect::from_min_size(Pos2::new(rect.left(), *y), Vec2::new(rect.width(), height));
    *y += height;
    row
}

fn meters(ui: &mut egui::Ui, rect: Rect, view: &View, r: &Readings) {
    ui.allocate_rect(rect, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, PANEL);

    let mut y = rect.top() + 10.0;

    // Peaks, in dBFS.
    let peak_range = (PEAK_FLOOR, 0.0);
    let (_, bar, _) = columns(next_row(&mut y, rect, 16.0));
    scale_ticks(
        &painter,
        bar,
        peak_range,
        &[-60.0, -48.0, -36.0, -24.0, -12.0, -6.0, 0.0],
        |t| format!("{t:.0}"),
    );
    for (name, live, max, unit) in [
        ("Peak", view.peak_db, r.max_peak, "dB"),
        ("True peak", view.true_peak_db, r.max_true_peak, "dBTP"),
    ] {
        let row = next_row(&mut y, rect, 40.0);
        let (label, bar, value) = columns(row.shrink2(Vec2::new(0.0, 5.0)));
        let channels = r.channels.max(1);
        let gap = 3.0;
        let h = (bar.height() - gap * (channels - 1) as f32) / channels as f32;
        for ch in 0..channels {
            let lane = Rect::from_min_size(
                Pos2::new(bar.left(), bar.top() + ch as f32 * (h + gap)),
                Vec2::new(bar.width(), h),
            );
            let color = if live[ch] > TRUE_PEAK_CEILING {
                RED
            } else {
                PEAK
            };
            fill_bar(&painter, lane, fraction(live[ch], peak_range), color);
            if max[ch].is_finite() {
                marker(&painter, lane, fraction(max[ch], peak_range), MUTED);
            }
        }
        let worst = max[0].max(if channels > 1 { max[1] } else { max[0] });
        let color = if worst > TRUE_PEAK_CEILING { RED } else { TEXT };
        row_text(&painter, label, value, name, db_text(worst, unit), color);
    }

    y += 10.0;
    // Loudness, on the LU scale around the target.
    let (_, bar, _) = columns(next_row(&mut y, rect, 16.0));
    let ticks = lu_ticks(r.scale);
    let (target, units) = (r.target, r.units);
    scale_ticks(&painter, bar, r.scale, &ticks, |t| match units {
        Units::Relative => format!("{t:+.0}"),
        Units::Absolute => format!("{:.0}", t + target),
    });

    let target_x = bar.left() + bar.width() * fraction(0.0, r.scale);
    let loudness_top = y;
    for (name, lufs, max) in [
        ("Momentary", r.momentary, Some(r.momentary_max)),
        ("Short-term", r.short_term, None),
        ("Short max", r.short_term_max, None),
        ("Integrated", r.integrated, None),
    ] {
        let row = next_row(&mut y, rect, 48.0);
        let (label, bar, value) = columns(row.shrink2(Vec2::new(0.0, 9.0)));
        let lu = lufs - r.target;
        let color = loudness_color(lu);
        fill_bar(&painter, bar, fraction(lu, r.scale), color);
        if let Some(max) = max.filter(|m| m.is_finite()) {
            marker(&painter, bar, fraction(max - r.target, r.scale), MUTED);
        }
        let text_color = if lufs.is_finite() { color } else { MUTED };
        row_text(
            &painter,
            label,
            value,
            name,
            r.loudness_text(lufs),
            text_color,
        );
    }

    // The loudness range, drawn as the span it covers.
    let row = next_row(&mut y, rect, 48.0);
    let (label, bar, value) = columns(row.shrink2(Vec2::new(0.0, 9.0)));
    painter.rect_filled(bar, 3.0, TRACK);
    let text = match r.range {
        Some((low, high)) => {
            let a = fraction(low - r.target, r.scale);
            let b = fraction(high - r.target, r.scale);
            let span = Rect::from_x_y_ranges(
                bar.left() + bar.width() * a
                    ..=(bar.left() + bar.width() * b).max(bar.left() + bar.width() * a + 2.0),
                bar.y_range(),
            );
            painter.rect_filled(span, 3.0, BLUE.gamma_multiply(0.8));
            format!("{:.1} LU", high - low)
        }
        None => "–".to_owned(),
    };
    row_text(
        &painter,
        label,
        value,
        "Range",
        text,
        if r.range.is_some() { TEXT } else { MUTED },
    );

    // The target line through every loudness bar.
    painter.line_segment(
        [
            Pos2::new(target_x, loudness_top),
            Pos2::new(target_x, y - 6.0),
        ],
        Stroke::new(1.0_f32, TEXT.gamma_multiply(0.5)),
    );

    // Summary figures along the bottom.
    let tp = r.max_true_peak[0].max(r.max_true_peak[1]);
    let plr = tp - r.integrated;
    let stats = [
        ("Target", format!("{:.1} LUFS", r.target)),
        (
            "Integrated",
            if r.integrated.is_finite() {
                format!("{:.1} LUFS", r.integrated)
            } else {
                "–".into()
            },
        ),
        (
            "PLR",
            if plr.is_finite() {
                format!("{plr:.1} LU")
            } else {
                "–".into()
            },
        ),
        (
            "Gain to target",
            if r.integrated.is_finite() {
                format!("{:+.1} dB", r.target - r.integrated)
            } else {
                "–".into()
            },
        ),
    ];
    let bottom = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.bottom() - 46.0),
        rect.max - Vec2::new(12.0, 8.0),
    );
    painter.line_segment(
        [bottom.left_top(), bottom.right_top()],
        Stroke::new(1.0_f32, GRID),
    );
    let cell_w = bottom.width() / stats.len() as f32;
    for (i, (name, value)) in stats.iter().enumerate() {
        let x = bottom.left() + cell_w * i as f32;
        painter.text(
            Pos2::new(x, bottom.top() + 8.0),
            Align2::LEFT_TOP,
            *name,
            FontId::proportional(11.0),
            MUTED,
        );
        painter.text(
            Pos2::new(x, bottom.top() + 22.0),
            Align2::LEFT_TOP,
            value,
            FontId::monospace(14.0),
            TEXT,
        );
    }
}

fn graph(ui: &mut egui::Ui, rect: Rect, view: &mut View, shared: &Shared, r: &Readings) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, PANEL);

    // Controls along the top.
    let bar = Rect::from_min_size(
        rect.min + Vec2::new(10.0, 8.0),
        Vec2::new(rect.width() - 20.0, 24.0),
    );
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    controls.label(egui::RichText::new("History").strong());
    controls.add_space(8.0);
    for (i, (name, _)) in SPANS.iter().enumerate() {
        if controls.selectable_label(view.span == i, *name).clicked() {
            view.span = i;
        }
    }
    let written = shared.history.written.load(Ordering::Acquire);
    controls.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let paused = view.paused_at.is_some();
        if ui
            .selectable_label(paused, if paused { "▶ Resume" } else { "⏸ Pause" })
            .clicked()
        {
            view.paused_at = if paused { None } else { Some(written) };
        }
    });
    // A reset empties the history, so a pause from before it no longer applies.
    if view.paused_at.is_some_and(|p| p > written) {
        view.paused_at = None;
    }

    let plot = Rect::from_min_max(
        rect.min + Vec2::new(46.0, 42.0),
        rect.max - Vec2::new(12.0, 30.0),
    );
    painter.rect_filled(plot, 2.0, BG);
    let y_for = |lu: f32| plot.bottom() - plot.height() * fraction(lu, r.scale);

    for t in lu_ticks(r.scale) {
        let y = y_for(t);
        let zero = t.abs() < 0.01;
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(
                1.0_f32,
                if zero {
                    TEXT.gamma_multiply(0.45)
                } else {
                    GRID
                },
            ),
        );
        let label = match r.units {
            Units::Relative => format!("{t:+.0}"),
            Units::Absolute => format!("{:.0}", t + r.target),
        };
        painter.text(
            Pos2::new(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            label,
            FontId::proportional(10.5),
            MUTED,
        );
    }

    let seconds = SPANS[view.span].1;
    let points = (seconds * STEPS_PER_SECOND).min(HISTORY_LEN);
    let end = view.paused_at.unwrap_or(written);
    let available = end.min(HISTORY_LEN).min(points);
    let x_for = |age: usize| plot.right() - plot.width() * age as f32 / points as f32;

    // Time labels every fifth of the span.
    for i in 0..=5 {
        let age = points * i / 5;
        let x = x_for(age);
        painter.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            Stroke::new(1.0_f32, GRID.gamma_multiply(0.6)),
        );
        let secs = age / STEPS_PER_SECOND;
        let label = if secs == 0 {
            "now".to_owned()
        } else if secs % 60 == 0 {
            format!("-{}m", secs / 60)
        } else {
            format!("-{secs}s")
        };
        painter.text(
            Pos2::new(x, plot.bottom() + 4.0),
            Align2::CENTER_TOP,
            label,
            FontId::proportional(10.5),
            MUTED,
        );
    }

    // One column per pixel: the short-term loudness filled in, the momentary as a line.
    let columns = plot.width().floor().max(1.0) as usize;
    let mut momentary_line = Vec::with_capacity(columns);
    let floor_y = plot.bottom();
    for col in 0..columns {
        let age_hi = points * (columns - col) / columns;
        let age_lo = points * (columns - col - 1) / columns;
        let (mut st, mut m) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for age in age_lo..age_hi.max(age_lo + 1) {
            if age >= available {
                break;
            }
            let slot = (end - 1 - age) % HISTORY_LEN;
            st = st.max(shared.history.short_term[slot].load(Ordering::Relaxed));
            m = m.max(shared.history.momentary[slot].load(Ordering::Relaxed));
        }
        let x = plot.left() + col as f32 + 0.5;
        if st.is_finite() {
            let lu = st - r.target;
            let y = y_for(lu);
            painter.line_segment(
                [Pos2::new(x, floor_y), Pos2::new(x, y)],
                Stroke::new(1.0_f32, loudness_color(lu).gamma_multiply(0.35)),
            );
            painter.circle_filled(Pos2::new(x, y), 0.9, loudness_color(lu));
        }
        if m.is_finite() {
            momentary_line.push(Pos2::new(x, y_for(m - r.target)));
        } else if momentary_line.len() > 1 {
            painter.add(Shape::line(
                std::mem::take(&mut momentary_line),
                Stroke::new(1.0_f32, TEXT.gamma_multiply(0.7)),
            ));
        } else {
            momentary_line.clear();
        }
    }
    if momentary_line.len() > 1 {
        painter.add(Shape::line(
            momentary_line,
            Stroke::new(1.0_f32, TEXT.gamma_multiply(0.7)),
        ));
    }

    // The integrated loudness so far.
    if r.integrated.is_finite() {
        let y = y_for(r.integrated - r.target);
        painter.add(Shape::dashed_line(
            &[Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.5_f32, AMBER),
            6.0,
            4.0,
        ));
        painter.text(
            Pos2::new(plot.left() + 6.0, y - 3.0),
            Align2::LEFT_BOTTOM,
            format!("Integrated {}", r.loudness_text(r.integrated)),
            FontId::proportional(11.0),
            AMBER,
        );
    }
    painter.rect_stroke(
        plot,
        CornerRadius::same(2),
        Stroke::new(1.0_f32, GRID),
        StrokeKind::Inside,
    );

    // A legend in the top right.
    let font = FontId::proportional(11.0);
    let mut x = plot.right() - 8.0;
    let y = plot.top() + 14.0;
    for (name, short_term) in [("short-term", true), ("momentary", false)] {
        let text = painter.text(
            Pos2::new(x, y),
            Align2::RIGHT_CENTER,
            name,
            font.clone(),
            MUTED,
        );
        let swatch = Rect::from_center_size(
            Pos2::new(text.left() - 12.0, y),
            if short_term {
                Vec2::new(8.0, 8.0)
            } else {
                Vec2::new(12.0, 1.5)
            },
        );
        let color = if short_term {
            GREEN.gamma_multiply(0.7)
        } else {
            TEXT.gamma_multiply(0.7)
        };
        painter.rect_filled(swatch, 1.0, color);
        x = swatch.left() - 14.0;
    }
}
