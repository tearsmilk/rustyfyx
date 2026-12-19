//! DeltaTracker.Timer with separate simulation and UI clocks.
pub struct Timer {
    ms_per_tick: f32,
    last_ms: i64,
    last_ui_ms: i64,
    delta: f32,
    residual: f32,
    ui_delta: f32,
    paused: Option<f32>,
    frozen: bool,
}
impl Timer {
    pub fn new(ticks_per_second: f32, now: i64) -> Self {
        assert!(ticks_per_second.is_finite() && ticks_per_second > 0.);
        Self {
            ms_per_tick: 1000. / ticks_per_second,
            last_ms: now,
            last_ui_ms: now,
            delta: 0.,
            residual: 0.,
            ui_delta: 0.,
            paused: None,
            frozen: false,
        }
    }
    pub fn advance_game(&mut self, now: i64, target: impl FnOnce(f32) -> f32) -> i32 {
        let ms = target(self.ms_per_tick);
        assert!(ms.is_finite() && ms > 0.);
        self.delta = now.wrapping_sub(self.last_ms) as f32 / ms;
        self.last_ms = now;
        self.residual += self.delta;
        let ticks = self.residual as i32;
        self.residual -= ticks as f32;
        ticks
    }
    pub fn advance_real(&mut self, now: i64) {
        self.ui_delta = now.wrapping_sub(self.last_ui_ms) as f32 / self.ms_per_tick;
        self.last_ui_ms = now;
    }
    pub fn set_paused(&mut self, paused: bool) {
        if paused {
            self.paused.get_or_insert(self.residual);
        } else if let Some(r) = self.paused.take() {
            self.residual = r;
        }
    }
    pub fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
    }
    pub fn game_delta(&self) -> f32 {
        self.delta
    }
    pub fn partial_tick(&self, ignore_frozen: bool) -> f32 {
        if self.frozen && !ignore_frozen {
            1.
        } else {
            self.paused.unwrap_or(self.residual)
        }
    }
    pub fn real_delta(&self) -> f32 {
        if self.ui_delta > 7. {
            0.5
        } else {
            self.ui_delta
        }
    }
}
