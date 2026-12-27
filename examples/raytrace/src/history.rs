//! Only the blocked-ray count survives between draws. Camera and scene
//! changes invalidate both submission slots. Sun, water and scene color
//! are evaluated from the current frame even when the count is reused.
use crate::settings::Quality;

// The two high bits are private push constants. User controls occupy bits 0..7.
const STORE: u32 = 1 << 8;
const REUSE: u32 = 1 << 9;

// One word per lighting pixel, capped at 32 MiB for each of two slots.
pub fn bytes(width: u32, height: u32) -> Option<u64> {
    let pixels = u64::from(width) * u64::from(height);
    (1..=8 * 1024 * 1024).contains(&pixels).then(|| pixels * 4)
}

#[derive(PartialEq)]
pub struct View {
    pub scene: u64,
    pub eye: [f64; 3],
    pub clip_to_world: [f32; 16],
    pub extent: [u32; 2],
    pub quality: Quality,
}

#[derive(Default)]
pub struct History {
    last: Option<(u64, View)>,
    stationary: bool,
    #[cfg(feature = "validation")]
    fresh: u64,
    #[cfg(feature = "validation")]
    reused: u64,
}

impl History {
    pub fn flags(&mut self, submission: u64, view: View, allocated: bool) -> u32 {
        if !allocated || !view.quality.ambient_occlusion() {
            self.last = None;
            self.stationary = false;
            return 0;
        }
        let same = self
            .last
            .as_ref()
            .is_some_and(|(last, prior)| last.checked_add(1) == Some(submission) && *prior == view);
        // Even a one-frame move, pause, effect toggle or resize invalidates
        // the old contents of both slots, including a return to the same pose.
        let reuse = same && self.stationary;
        self.stationary = same;
        self.last = Some((submission, view));
        #[cfg(feature = "validation")]
        {
            self.fresh += u64::from(!reuse);
            self.reused += u64::from(reuse);
        }
        if reuse { STORE | REUSE } else { STORE }
    }
}

#[cfg(feature = "validation")]
impl Drop for History {
    fn drop(&mut self) {
        println!(
            "RUST_RAYTRACE_HISTORY fresh={} reused={}",
            self.fresh, self.reused
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View {
            scene: 17,
            eye: [0.5, 67., -9.5],
            clip_to_world: [0.; 16],
            extent: [1920, 1080],
            quality: Quality::DEFAULT,
        }
    }

    fn warmed() -> History {
        let mut history = History::default();
        assert_eq!(history.flags(10, view(), true), STORE);
        assert_eq!(history.flags(11, view(), true), STORE);
        assert_eq!(history.flags(12, view(), true), STORE | REUSE);
        history
    }

    #[test]
    fn even_a_single_changed_view_discards_both_slots() {
        for change in 0..7 {
            let mut changed = view();
            match change {
                0 => changed.scene += 1,
                1 => changed.eye[0] = 0.500_000_001,
                2 => changed.clip_to_world[7] = 0.000_001,
                3 => changed.extent[0] -= 1,
                4 => changed.quality.rays = 8,
                5 => changed.quality.bounces = 0,
                _ => changed.quality.scale = 1,
            }
            let mut history = warmed();
            assert_eq!(history.flags(13, changed, true), STORE);
            assert_eq!(history.flags(14, view(), true), STORE);
            assert_eq!(history.flags(15, view(), true), STORE);
            assert_eq!(history.flags(16, view(), true), STORE | REUSE);
        }
    }

    #[test]
    fn idle_missing_or_out_of_order_submissions_cannot_reuse() {
        for id in [0, 12, 14, 21, u64::MAX] {
            let mut history = warmed();
            assert_eq!(history.flags(id, view(), true), STORE);
            assert_eq!(history.flags(id.wrapping_add(1), view(), true), STORE);
        }
        for allocated in [true, false] {
            let mut history = warmed();
            let mut off = view();
            if allocated {
                off.quality.flags = 0;
            }
            assert_eq!(history.flags(13, off, allocated), 0);
            assert_eq!(history.flags(14, view(), true), STORE);
            assert_eq!(history.flags(15, view(), true), STORE);
            assert_eq!(history.flags(16, view(), true), STORE | REUSE);
        }
    }

    #[test]
    fn storage_is_bounded_even_for_extreme_extents() {
        assert_eq!(bytes(960, 540), Some(2_073_600));
        assert_eq!(bytes(3840, 2160), Some(33_177_600));
        assert_eq!(bytes(4096, 2048), Some(32 * 1024 * 1024));
        assert_eq!(bytes(4096, 2049), None);
        assert_eq!(bytes(u32::MAX, u32::MAX), None);
        assert_eq!(bytes(0, 1080), None);
    }
}
