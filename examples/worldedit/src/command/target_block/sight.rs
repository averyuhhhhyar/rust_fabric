// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A sight window contains coordinates only. Stop masks and block reads
//! belong to the JVM visitor and run only when it reaches each cell.
use super::{Point, Sight};

impl Sight {
    pub(super) fn advance(&mut self, spacing: f64, budget: &mut usize) -> Option<Point> {
        let previous = self.point();
        while *budget > 0 {
            *budget -= 1;
            let distance = self.distance + spacing;
            if distance == self.distance {
                // A sub-ULP step must not spin forever at the same distance.
                self.distance = f64::INFINITY;
                return None;
            }
            self.distance = distance;
            for (coord, change) in self.current.iter_mut().zip(self.step) {
                *coord += change;
            }
            // TargetBlock's face fallback observes the first out-of-range step.
            if self.distance > self.range {
                return None;
            }
            let next = self.point();
            if next != previous {
                return Some(next);
            }
        }
        None
    }
}

/// Return the number of XYZ triples written. A negative count includes
/// the terminal step, which is observable through getAnyTargetBlockFace.
/// A very short step can exhaust the work budget before crossing a cell.
/// Return zero after advancing the cursor, or MIN for an invalid request.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SightLines", abi = "panama")]
fn cells(state: &mut [f64], output: &mut [i32], range: i32, spacing: f64) -> i32 {
    let [x, y, z, dx, dy, dz, distance] = state else {
        return i32::MIN;
    };
    let (slots, tail) = output.as_chunks_mut::<3>();
    if slots.is_empty()
        || !tail.is_empty()
        || distance.is_nan()
        || !spacing.is_finite()
        || spacing <= 0.
    {
        return i32::MIN;
    }
    let mut sight = Sight {
        current: [*x, *y, *z],
        step: [*dx, *dy, *dz],
        distance: *distance,
        range: f64::from(range),
    };
    // Bound each foreign call even for a caller-supplied tiny step.
    let mut budget = 4096;
    let mut count = 0;
    for slot in slots {
        let point = sight.advance(spacing, &mut budget);
        if point.is_none() && sight.distance <= sight.range {
            break;
        }
        count += 1;
        let p = point.unwrap_or_else(|| sight.point());
        *slot = [p.x, p.y, p.z];
        if point.is_none() {
            count = -count;
            break;
        }
    }
    [*x, *y, *z] = sight.current;
    *distance = sight.distance;
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_continue_across_boundaries_and_keep_one_terminal_step() {
        let mut state = [-1.5, 3.0, 15.75, 0., 0., 0.25, 0.];
        let mut slots = [-1; 6];
        assert_eq!(cells(&mut state, &mut slots, 3, 0.25), 2);
        assert_eq!(slots, [-2, 3, 16, -2, 3, 17]);
        assert_eq!(state[6], 1.25);
        assert_eq!(cells(&mut state, &mut slots, 3, 0.25), -2);
        assert_eq!(slots, [-2, 3, 18, -2, 3, 19]);
        assert_eq!(state[6], 3.25);
        assert_eq!(cells(&mut state, &mut slots, 3, 0.25), -1);
        assert_eq!(state[6], 3.5);
    }

    #[test]
    fn small_steps_can_resume_without_exposing_a_duplicate_point() {
        let spacing = 1. / 8192.;
        let mut state = [0., 0., 0., spacing, 0., 0., 0.];
        let mut slots = [-1; 3];
        assert_eq!(cells(&mut state, &mut slots, 1, spacing), 0);
        assert_eq!(state[6], 0.5);
        assert_eq!(slots, [-1; 3]);
        assert_eq!(cells(&mut state, &mut slots, 1, spacing), 1);
        assert_eq!(slots, [1, 0, 0]);
        assert_eq!(state[6], 1.);
    }

    #[test]
    fn invalid_windows_do_not_advance_or_publish() {
        let start = [0., 0., 0., 0., 0., 1., 0.];
        let mut state = start;
        let mut slots = [-1; 3];
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            assert_eq!(cells(&mut state, &mut slots, 2, invalid), i32::MIN);
        }
        assert_eq!(cells(&mut state[..6], &mut slots, 2, 1.), i32::MIN);
        assert_eq!(cells(&mut state, &mut slots[..2], 2, 1.), i32::MIN);
        assert_eq!(cells(&mut state, &mut [], 2, 1.), i32::MIN);
        assert_eq!(state, start);
        assert_eq!(slots, [-1; 3]);
    }
}
