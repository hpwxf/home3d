//! Start-up and frame timings, shown in the app's diagnostics so that a tablet can be measured without tools
//! (the method of the lot-0c spike, `docs/plan/avancement/etape-0.md`).

/// The last frames' durations, for a mean and a 95th percentile.
#[derive(Debug, Clone, Default)]
pub(crate) struct FrameStats {
    durations_ms: Vec<f32>,
    next: usize,
}

/// How many frames the statistics cover: two seconds at 60 Hz.
const WINDOW: usize = 120;

impl FrameStats {
    /// Records one frame's duration.
    pub(crate) fn push(&mut self, milliseconds: f32) {
        if self.durations_ms.len() < WINDOW {
            self.durations_ms.push(milliseconds);
        } else {
            self.durations_ms[self.next] = milliseconds;
        }
        self.next = (self.next + 1) % WINDOW;
    }

    /// The mean duration, milliseconds.
    pub(crate) fn mean(&self) -> f32 {
        if self.durations_ms.is_empty() {
            return 0.0;
        }
        #[expect(clippy::cast_precision_loss, reason = "at most WINDOW frames")]
        let count = self.durations_ms.len() as f32;
        self.durations_ms.iter().sum::<f32>() / count
    }

    /// The 95th percentile duration, milliseconds: what a stutter looks like.
    pub(crate) fn p95(&self) -> f32 {
        let mut sorted = self.durations_ms.clone();
        sorted.sort_by(f32::total_cmp);
        sorted
            .get((sorted.len() * 95 / 100).min(sorted.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0)
    }
}

pub use clock::mark_start;
pub(crate) use clock::since_start_ms;

#[cfg(not(target_arch = "wasm32"))]
mod clock {
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();

    /// Marks the process start; `main` calls it first.
    pub fn mark_start() {
        START.get_or_init(Instant::now);
    }

    /// Milliseconds since `mark_start`.
    #[must_use]
    pub(crate) fn since_start_ms() -> f64 {
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }
}

#[cfg(target_arch = "wasm32")]
mod clock {
    /// Nothing to do in a browser: time counts from the page's navigation start, download and compile included.
    pub fn mark_start() {}

    /// Milliseconds since the page's navigation started.
    #[must_use]
    pub(crate) fn since_start_ms() -> f64 {
        web_sys::window()
            .and_then(|window| window.performance())
            .map_or(0.0, |performance| performance.now())
    }
}

#[cfg(test)]
mod tests {
    use super::FrameStats;

    #[test]
    fn p95_ignores_a_single_spike_in_a_long_run() {
        let mut stats = FrameStats::default();
        for _ in 0..119 {
            stats.push(16.0);
        }
        stats.push(100.0);
        assert!((stats.p95() - 16.0).abs() < f32::EPSILON);
        assert!(stats.mean() > 16.0);
    }

    #[test]
    fn empty_stats_read_zero() {
        let stats = FrameStats::default();
        assert!(stats.mean().abs() < f32::EPSILON && stats.p95().abs() < f32::EPSILON);
    }
}
