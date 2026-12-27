// SPDX-License-Identifier: GPL-3.0-or-later

// Java mask callbacks supply one squared distance and one random sample.
// The brush calls this directly with its own sample, without crossing the ABI.
#[fabric::java_export(class = "dev.rustfabric.worldedit.Splatter", abi = "panama")]
pub(super) fn accepts(distance_sq: f64, radius: f64, decay: f64, sample: f64) -> bool {
    sample > distance_sq / (radius * radius) * decay * 2.
}

#[cfg(test)]
mod tests {
    use super::accepts;

    #[test]
    fn compares_strictly_without_rounding_decay_or_saturating_the_radius() {
        assert!(!accepts(1., 2., 0.5, 0.25));
        assert!(accepts(1., 2., 0.5, 0.25f64.next_up()));
        assert!(!accepts(0., 0., 0., 0.5));
        assert!(accepts(1., -2., 0.5, 0.3));
        assert!(accepts(-1., 1., 1., 0.));
    }
}
