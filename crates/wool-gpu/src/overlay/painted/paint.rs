// Ported from the author's own panels for two earlier loaders (their `hud.rs`): the palette.
//! What a painted panel is drawn from: the figures of the moment ([`Snapshot`]) and the palette.

/// The figures a painted panel is drawn from, taken every half second.
#[derive(Clone)]
pub(super) struct Snapshot {
    /// The title's frame rate, its frame time and the 1 % low's rate.
    pub(super) fps: f64,
    pub(super) frame_ms: f64,
    pub(super) low1_fps: f64,
    /// Frame generation: frames shown for each of the title's (0: off), and whether it is AMD's.
    pub(super) generation: (u32, bool),
    /// Why frame generation stands still, once it does for longer than a moment.
    pub(super) still: Option<crate::fgstill::Why>,
    /// The frames a second the screen shows (generated ones included).
    pub(super) screen_fps: f64,
    /// Whether any frame counts yet (until then the figures show "--").
    pub(super) counted: bool,
    /// The last frames' times (milliseconds, oldest first), for the line.
    pub(super) times: Vec<f32>,
    /// The rate is down: the last while's frames take a fifth longer than the minute's median.
    pub(super) dip: bool,
    pub(super) height: u32,
}

impl Snapshot {
    /// Frame generation: `None` off; `Some(true)` while it generates (the screen's rate is
    /// above the title's), `Some(false)` while it is on and shows the title's frames as they are
    /// (a menu, the map, a loading screen).
    pub(super) fn generating(&self) -> Option<bool> {
        (self.generation.0 > 1).then(|| generates(self.screen_fps, self.fps))
    }

    /// The rate the panels show large: the screen's with frame generation on, else the
    /// title's.
    pub(super) fn shown_fps(&self) -> f64 {
        if self.generating().is_some() { self.screen_fps } else { self.fps }
    }
}

/// Whether frames are generated: the screen shows a tenth more frames than the title makes.
pub(super) fn generates(screen: f64, title: f64) -> bool {
    screen > title * 1.1
}

/// The mark beside the large rate with frame generation: its factor and the title's own rate.
pub(super) fn mark(each: u32, title: f64) -> String {
    format!("\u{d7}{each} \u{b7} {title:.0}")
}

