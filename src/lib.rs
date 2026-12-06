use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

mod editor;
pub mod meter;

use meter::{Meter, STEPS_PER_SECOND};

/// How much loudness history the graph keeps: five minutes at ten points a second.
pub const HISTORY_LEN: usize = 5 * 60 * STEPS_PER_SECOND;

/// The loudness of each 100 ms step, as a ring the audio thread writes and the editor reads.
pub struct History {
    pub momentary: Box<[AtomicF32]>,
    pub short_term: Box<[AtomicF32]>,
    /// How many points were written since the last reset. Point `i` is at `i % HISTORY_LEN`.
    pub written: AtomicUsize,
}

impl History {
    fn new() -> Self {
        let ring = || {
            (0..HISTORY_LEN)
                .map(|_| AtomicF32::new(f32::NEG_INFINITY))
                .collect()
        };
        Self {
            momentary: ring(),
            short_term: ring(),
            written: AtomicUsize::new(0),
        }
    }
}

/// What the audio thread hands to the editor. Loudness is in LUFS and LU, peaks are linear.
pub struct Shared {
    pub momentary: AtomicF32,
    pub short_term: AtomicF32,
    pub integrated: AtomicF32,
    pub momentary_max: AtomicF32,
    pub short_term_max: AtomicF32,
    /// The short-term loudness at the 10th and 95th percentiles; their gap is the range.
    pub range_low: AtomicF32,
    pub range_high: AtomicF32,

    /// Peaks since the editor last took them, which it does by swapping in zero.
    pub recent_peak: [AtomicF32; 2],
    pub recent_true_peak: [AtomicF32; 2],
    /// Peaks since the last reset.
    pub max_peak: [AtomicF32; 2],
    pub max_true_peak: [AtomicF32; 2],

    pub channels: AtomicUsize,
    pub history: History,
    /// The editor sets this to have the audio thread reset the measurement.
    pub reset_requested: AtomicBool,
}

impl Shared {
    fn new() -> Self {
        let neg = || AtomicF32::new(f32::NEG_INFINITY);
        let zero = || AtomicF32::new(0.0);
        Self {
            momentary: neg(),
            short_term: neg(),
            integrated: neg(),
            momentary_max: neg(),
            short_term_max: neg(),
            range_low: neg(),
            range_high: neg(),
            recent_peak: [zero(), zero()],
            recent_true_peak: [zero(), zero()],
            max_peak: [zero(), zero()],
            max_true_peak: [zero(), zero()],
            channels: AtomicUsize::new(2),
            history: History::new(),
            reset_requested: AtomicBool::new(false),
        }
    }

    fn publish(&self, meter: &Meter) {
        let store = |a: &AtomicF32, v: f64| a.store(v as f32, Ordering::Relaxed);
        store(&self.momentary, meter.momentary);
        store(&self.short_term, meter.short_term);
        store(&self.integrated, meter.integrated);
        store(&self.momentary_max, meter.momentary_max);
        store(&self.short_term_max, meter.short_term_max);
        let (low, high) = meter
            .range
            .unwrap_or((f64::NEG_INFINITY, f64::NEG_INFINITY));
        store(&self.range_low, low);
        store(&self.range_high, high);
    }

    fn push_history(&self, meter: &Meter) {
        let i = self.history.written.load(Ordering::Relaxed);
        let slot = i % HISTORY_LEN;
        self.history.momentary[slot].store(meter.momentary as f32, Ordering::Relaxed);
        self.history.short_term[slot].store(meter.short_term as f32, Ordering::Relaxed);
        self.history.written.store(i + 1, Ordering::Release);
    }

    fn publish_peaks(&self, meter: &mut Meter) {
        for ch in 0..2 {
            // A mono input shows the same peaks on both bars.
            let src = ch.min(meter.channels() - 1);
            let recent = meter.take_recent_peaks(src);
            let max = meter.max_peaks(src);
            self.recent_peak[ch].fetch_max(recent.sample as f32, Ordering::Relaxed);
            self.recent_true_peak[ch].fetch_max(recent.true_peak as f32, Ordering::Relaxed);
            self.max_peak[ch].store(max.sample as f32, Ordering::Relaxed);
            self.max_true_peak[ch].store(max.true_peak as f32, Ordering::Relaxed);
        }
    }

    fn clear(&self) {
        for a in [
            &self.momentary,
            &self.short_term,
            &self.integrated,
            &self.momentary_max,
            &self.short_term_max,
            &self.range_low,
            &self.range_high,
        ] {
            a.store(f32::NEG_INFINITY, Ordering::Relaxed);
        }
        for ch in 0..2 {
            self.recent_peak[ch].store(0.0, Ordering::Relaxed);
            self.recent_true_peak[ch].store(0.0, Ordering::Relaxed);
            self.max_peak[ch].store(0.0, Ordering::Relaxed);
            self.max_true_peak[ch].store(0.0, Ordering::Relaxed);
        }
        self.history.written.store(0, Ordering::Release);
    }
}

/// How far the loudness scales reach above and below the target, after EBU Tech 3343.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    /// -18 to +9 LU.
    #[id = "ebu-9"]
    #[name = "EBU +9"]
    Ebu9,
    /// -36 to +18 LU.
    #[id = "ebu-18"]
    #[name = "EBU +18"]
    Ebu18,
}

impl Scale {
    /// The bottom and top of the scale in LU relative to the target.
    pub fn range(self) -> (f32, f32) {
        match self {
            Scale::Ebu9 => (-18.0, 9.0),
            Scale::Ebu18 => (-36.0, 18.0),
        }
    }
}

/// Whether loudness reads relative to the target or in absolute terms.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    #[id = "lu"]
    #[name = "LU"]
    Relative,
    #[id = "lufs"]
    #[name = "LUFS"]
    Absolute,
}

pub struct LoudnessMeter {
    params: Arc<LoudnessParams>,
    editor_state: Arc<EguiEditorState>,
    shared: Arc<Shared>,
    /// Created in `activate()`, once the sample rate and channel count are known.
    meter: Option<Meter>,
    was_playing: bool,
}

#[derive(Params)]
pub struct LoudnessParams {
    /// The loudness to aim for, in LUFS.
    #[id = "target"]
    pub target: FloatParam,

    #[id = "scale"]
    pub scale: EnumParam<Scale>,

    #[id = "units"]
    pub units: EnumParam<Units>,

    /// Gain applied before measuring, so the meters show what leaves the plugin.
    #[id = "gain"]
    pub gain: FloatParam,

    /// Start a new measurement each time the host starts playing.
    #[id = "reset-on-play"]
    pub reset_on_play: BoolParam,
}

pub const GAIN_RANGE_DB: f32 = 24.0;

impl Default for LoudnessParams {
    fn default() -> Self {
        Self {
            target: FloatParam::new(
                "Target",
                -14.0,
                FloatRange::Linear {
                    min: -36.0,
                    max: 0.0,
                },
            )
            .with_step_size(0.5)
            .with_unit(" LUFS")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            scale: EnumParam::new("Scale", Scale::Ebu9).non_automatable(),
            units: EnumParam::new("Units", Units::Relative).non_automatable(),
            gain: FloatParam::new(
                "Output gain",
                0.0,
                FloatRange::Linear {
                    min: -GAIN_RANGE_DB,
                    max: GAIN_RANGE_DB,
                },
            )
            .with_step_size(0.01)
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            reset_on_play: BoolParam::new("Reset on play", true).non_automatable(),
        }
    }
}

impl Default for LoudnessMeter {
    fn default() -> Self {
        Self {
            params: Arc::new(LoudnessParams::default()),
            editor_state: editor::default_state(),
            shared: Arc::new(Shared::new()),
            meter: None,
            was_playing: false,
        }
    }
}

impl Plugin for LoudnessMeter {
    const NAME: &'static str = "Open Loudness Meter";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    type Editor = editor::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.editor_state.clone(), self.params.clone(), self.shared.clone())
    }

    fn activate(
        &mut self,
        audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let channels = audio_io_layout
            .main_input_channels
            .map_or(2, |c| c.get() as usize)
            .min(2);
        self.meter = Some(Meter::new(buffer_config.sample_rate, channels));
        self.shared.channels.store(channels, Ordering::Relaxed);
        self.shared.clear();
        true
    }

    fn reset(&mut self) {
        if let Some(meter) = self.meter.as_mut() {
            meter.reset();
        }
        self.shared.clear();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(meter) = self.meter.as_mut() else {
            return ProcessStatus::Normal;
        };

        let playing = context.transport().playing;
        let started = playing && !self.was_playing;
        self.was_playing = playing;
        let requested = self.shared.reset_requested.swap(false, Ordering::Relaxed);
        if requested || (started && self.params.reset_on_play.value()) {
            meter.reset();
            self.shared.clear();
        }

        for mut samples in buffer.iter_samples() {
            let gain = util::db_to_gain(self.params.gain.smoothed.next());
            for s in samples.iter_mut() {
                *s *= gain;
            }
            if meter.push_frame(samples.iter_mut().map(|s| *s)) {
                self.shared.publish(meter);
                self.shared.push_history(meter);
            }
        }
        self.shared.publish_peaks(meter);

        ProcessStatus::Normal
    }
}

impl ClapPlugin for LoudnessMeter {
    const CLAP_ID: &'static str = "com.hamelatoire.loudness";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("An EBU R128 loudness meter with true peak and loudness range");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Analyzer,
        ClapFeature::Utility,
        ClapFeature::Mono,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for LoudnessMeter {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireLoudn";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Fx,
        Vst3SubCategory::Analyzer,
        Vst3SubCategory::Tools,
    ];
}

nice_export_clap!(LoudnessMeter);
nice_export_vst3!(LoudnessMeter);
