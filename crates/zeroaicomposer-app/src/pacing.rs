// SPDX-License-Identifier: MIT
//! How regular the pictures of a ride were, written once it is over to `~/.local/share/zeroaicomposer/surf.log`.

use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Pacing {
    last: Option<Instant>,
    /// Between two pictures, to draw one, to send it to the panel; in milliseconds.
    gaps: Vec<f32>,
    draws: Vec<f32>,
    sends: Vec<f32>,
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

/// Median, 95th percentile and worst.
fn spread(values: &mut [f32]) -> String {
    values.sort_by(f32::total_cmp);
    let at = |share: usize| values.get(values.len().saturating_sub(1) * share / 100).copied().unwrap_or(0.0);
    format!("{:.1} / {:.1} / {:.1} ms", at(50), at(95), at(100))
}

impl Pacing {
    pub fn frame(&mut self, start: Instant, draw: Duration, send: Duration) {
        if let Some(last) = self.last.replace(start) {
            self.gaps.push(ms(start - last));
        }
        self.draws.push(ms(draw));
        self.sends.push(ms(send));
    }

    fn summary(&mut self) -> Option<String> {
        let frames = self.draws.len();
        let text = (frames > 30).then(|| {
            format!(
                "{frames} frames (median / 95% / worst)\n between: {}\n drawing: {}\n sending: {}\n",
                spread(&mut self.gaps),
                spread(&mut self.draws),
                spread(&mut self.sends)
            )
        });
        *self = Pacing::default();
        text
    }

    /// Writes what was measured since the last report, if it was a ride of some length.
    pub fn report(&mut self) {
        if self.draws.is_empty() {
            return;
        }
        let Some(text) = self.summary() else { return };
        if let Some(dir) = zeroaicomposer_core::library::default_dir().and_then(|d| d.parent().map(|p| p.to_path_buf())) {
            if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join("surf.log"), text)) {
                eprintln!("zeroaicomposer: surf.log: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ride_is_summed_up_once() {
        let (t, d) = (Instant::now(), Duration::from_millis(5));
        let mut p = Pacing::default();
        for i in 0..50 {
            p.frame(t + Duration::from_millis(33 * i), d, d);
        }
        let text = p.summary().unwrap();
        assert!(text.starts_with("50 frames") && text.contains("between: 33.0 / 33.0 / 33.0 ms"), "{text}");
        assert!(p.summary().is_none());
    }
}
