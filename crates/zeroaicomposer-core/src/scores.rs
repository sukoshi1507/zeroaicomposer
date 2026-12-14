// SPDX-License-Identifier: MIT
//! The best score of each ride: a melody at a level. Kept as text, one `ride score` line each, the latest last.

use std::path::Path;

use crate::music::Tune;
use crate::surf::{Level, Theme};

/// Rides remembered; the oldest go first.
const MOST: usize = 500;
/// Raised when the roads or the scoring change: older scores are no longer to be compared.
const RULES: u64 = 3;

/// What names a ride: the notes and how they are timed, the level and the world. The sound and the band change nothing.
pub fn ride(tune: &Tune, level: Level, world: Theme) -> u64 {
    let head = [RULES, u64::from(tune.style), u64::from(tune.bpm), u64::from(tune.swing), level as u64, world as u64];
    let notes =
        tune.notes.iter().flat_map(|n| [n.midi.map_or(255, u64::from), (n.start * 100.0).round() as u64, (n.len * 100.0).round() as u64]);
    head.into_iter().chain(notes).fold(0xcbf2_9ce4_8422_2325, |h, v| (h ^ v).wrapping_mul(0x0100_0000_01b3))
}

fn read(path: &Path) -> Vec<(u64, u32)> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let (ride, score) = l.split_once(' ')?;
            Some((u64::from_str_radix(ride, 16).ok()?, score.parse().ok()?))
        })
        .collect()
}

pub fn best(path: &Path, ride: u64) -> Option<u32> {
    read(path).into_iter().find(|e| e.0 == ride).map(|e| e.1)
}

/// Keeps `score` if it beats what this ride has seen; whether it did.
pub fn keep(path: &Path, ride: u64, score: u32) -> std::io::Result<bool> {
    let mut all = read(path);
    if score == 0 || all.iter().any(|e| e.0 == ride && e.1 >= score) {
        return Ok(false);
    }
    all.retain(|e| e.0 != ride);
    all.push((ride, score));
    let kept = &all[all.len().saturating_sub(MOST)..];
    let text: String = kept.iter().map(|(r, s)| format!("{r:016x} {s}\n")).collect();
    crate::settings::write(path, &text)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::Timbre;
    use crate::settings::Settings;
    use crate::song::compose;

    #[test]
    fn only_a_better_score_replaces_the_kept_one() {
        let dir = std::env::temp_dir().join(format!("zeroaicomposer-test-{}-scores", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("scores");
        let tune = compose(&Settings::default(), 3);
        let a = ride(&tune, Level::Normal, Theme::City);
        assert_eq!(best(&path, a), None);
        assert!(!keep(&path, a, 0).unwrap());
        assert!(keep(&path, a, 120).unwrap());
        assert!(!keep(&path, a, 90).unwrap() && !keep(&path, a, 120).unwrap());
        assert!(keep(&path, a, 300).unwrap());
        assert_eq!(best(&path, a), Some(300));
        for other in 0..MOST as u64 {
            keep(&path, other, 1).unwrap();
        }
        assert_eq!((best(&path, a), read(&path).len()), (None, MOST));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_ride_is_the_melody_and_the_level_whatever_it_sounds_like() {
        let tune = compose(&Settings::default(), 3);
        let a = ride(&tune, Level::Normal, Theme::City);
        let mut dressed = tune.clone();
        (dressed.timbre, dressed.band, dressed.title) = (Timbre::Nes, false, "other".into());
        assert_eq!(ride(&dressed, Level::Normal, Theme::City), a);
        assert_ne!(ride(&tune, Level::Expert, Theme::City), a);
        assert_ne!(ride(&tune, Level::Normal, Theme::Ocean), a);
        assert_ne!(ride(&compose(&Settings::default(), 4), Level::Normal, Theme::City), a);
        // kept in the library and read back, it is still the same ride
        let dir = std::env::temp_dir().join(format!("zeroaicomposer-test-{}-ride", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::library::save(&dir, &tune, 1).unwrap();
        assert_eq!(ride(&crate::library::list(&dir)[0].tune, Level::Normal, Theme::City), a);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
