// SPDX-License-Identifier: MIT
//! Tests of this module.

use super::road::Section;
use super::*;
use zeroaicomposer_core::music::Form;
use zeroaicomposer_core::settings::Settings;
use zeroaicomposer_core::song::compose;

#[test]
fn every_road_turns_both_ways_climbs_plunges_and_jumps() {
    for style in 0..16 {
        for form in [Form::Short, Form::Long] {
            let track = Track::from_tune(&compose(&Settings { style, form, ..Settings::default() }, 6), Level::Normal);
            let road = Road::new(&track);
            let all = &road.sections[BEFORE as usize..];
            let span = |v: fn(&Section) -> f32| (all.iter().map(v).fold(f32::MAX, f32::min), all.iter().map(v).fold(f32::MIN, f32::max));
            let ((left, right), (down, up)) = (span(|s| s.bank), span(|s| s.slope));
            assert!(left < -0.15 && right > 0.15, "style {style} {form:?}: banks {left} {right}");
            assert!(down < -0.1 && up > 0.06, "style {style} {form:?}: slopes {down} {up}");
            assert!(all.iter().all(|s| s.yaw.abs() < 1.3 && s.floor < s.at.y - 3.0), "style {style}");
            let p = road.pose(20.5);
            assert!(p.right.dot(p.ahead).abs() < 1e-3 && p.up.dot(p.ahead).abs() < 1e-3 && p.up.y > 0.6);
            if form == Form::Long {
                assert!(!road.jumps.is_empty(), "style {style}: no jump");
            }
            for j in &road.jumps {
                assert!(
                    road.lift(j.at + j.leap / 2.0) > j.high * 0.9 && road.lift(j.at - 0.1) == 0.0 && road.lift(j.at + j.leap + 0.1) == 0.0
                );
                assert!(j.at + j.leap < track.distance(track.length));
            }
            assert!(road.jumps.windows(2).all(|w| w[1].at - w[0].at >= APART as f32), "style {style} {form:?}");
            assert_eq!(road.jumps.iter().filter(|j| j.void).count(), track.ravines.len(), "style {style} {form:?}");
            for j in road.jumps.iter().filter(|j| j.void) {
                assert!(road.missing(j.at + j.leap / 2.0) && !road.missing(j.at) && !road.missing(j.at + j.leap));
                assert!(road.lift(j.at + j.leap / 2.0) > 2.0);
            }
            if form == Form::Long {
                assert_eq!(road.jumps.iter().filter(|j| j.leap == GREAT.0).count(), 1, "style {style}");
            }
        }
    }
}

#[test]
fn the_flash_stays_at_the_edges() {
    let mut c = Canvas::new(SCREEN_W, SCREEN_H, 0);
    flash(&mut c, 0xffffff, 1.0);
    for (x, y) in [(0, 0), (319, 169), (0, 85), (319, 85), (160, 0), (160, 169)] {
        assert_ne!(c.get(x, y), Some(0), "{x} {y}");
    }
    for (x, y) in [(160, 85), (30, 30), (290, 140)] {
        assert_eq!(c.get(x, y), Some(0), "{x} {y}");
    }
}
