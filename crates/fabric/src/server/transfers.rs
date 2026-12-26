//! Rust-owned native spans borrowed by private, synchronous server adapters.
//! One command call can carry multiple input and output spans. The Java
//! TransferScope is closed even on exceptions, before any borrow ends.
use super::{
    blocks::{Edits, MAX_BATCH, Volume},
    commands::{Context, invalid},
};
use crate::Result;
use jni::{JValue, jni_sig, jni_str};

/// Restrict internal transfers to initialized native-endian primitives without
/// invalid bit patterns. Adding a width requires a matching Java accessor.
pub(super) trait Element {}
impl Element for i32 {}
impl Element for u8 {}

// Keep borrows attached to the argument array until the JNI call. The private
// Java adapter must bound the access, close its confined arena before returning
// and never save an address or delegate the operation to another thread.
pub(super) fn input<T: Element>(values: &[T]) -> Result<[JValue<'_>; 2]> {
    Ok([
        JValue::Long(values.as_ptr().expose_provenance() as i64),
        JValue::Int(i32::try_from(values.len()).map_err(|_| invalid())?),
    ])
}

pub(super) fn output<T: Element>(values: &mut [T]) -> Result<[JValue<'_>; 2]> {
    Ok([
        JValue::Long(values.as_mut_ptr().expose_provenance() as i64),
        JValue::Int(i32::try_from(values.len()).map_err(|_| invalid())?),
    ])
}

fn validate(count: Option<usize>, capacity: usize) -> Result<()> {
    if count == Some(capacity) && capacity <= MAX_BATCH {
        Ok(())
    } else {
        Err(invalid())
    }
}

impl Context<'_, '_> {
    /// Read a box into a reusable buffer, X fastest, then Z, then Y. The
    /// buffer must have exactly one word per position and at most MAX_BATCH
    /// words. Out-of-bounds positions are -1. No intermediate Java array.
    pub fn snapshot_into(&mut self, region: Volume, states: &mut [i32]) -> Result<()> {
        if !fabric_bindings::SERVER_SNAPSHOT_INTO {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.snapshot_into]__");
        }
        validate(region.size(), states.len())?;
        let Volume { min, max } = region;
        let [address, count] = output(states)?;
        self.env
            .call_method(
                self.raw,
                jni_str!("snapshotInto"),
                jni_sig!("(IIIIIIJI)V"),
                &[
                    JValue::Int(min.x),
                    JValue::Int(min.y),
                    JValue::Int(min.z),
                    JValue::Int(max.x),
                    JValue::Int(max.y),
                    JValue::Int(max.z),
                    address,
                    count,
                ],
            )?
            .v()
    }

    /// Read sparse XYZ points in input order. A repeated point produces
    /// another result, and an out-of-bounds point produces -1. Native spans
    /// are borrowed for this synchronous call only, including subslices.
    /// Use snapshot_into for a contiguous cuboid.
    pub fn snapshot_points_into(&mut self, points: &[[i32; 3]], states: &mut [i32]) -> Result<()> {
        if !fabric_bindings::SERVER_SNAPSHOT_POINTS_INTO {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.snapshot_points_into]__");
        }
        validate(Some(points.len()), states.len())?;
        if points.is_empty() {
            return Ok(());
        }
        let [coords, words] = input(points.as_flattened())?;
        let [results, count] = output(states)?;
        self.env
            .call_method(
                self.raw,
                jni_str!("snapshotPointsInto"),
                jni_sig!("(JIJI)V"),
                &[coords, words, results, count],
            )?
            .v()
    }

    /// Apply records in their original order, including repeated coordinates.
    /// Fill one previous state per record, or -1 for an unchanged, rejected
    /// or invalid write. As with apply(), a Java exception may leave partial
    /// changes in the world. In that case discard the contents of previous.
    pub fn apply_into(&mut self, edits: &Edits, previous: &mut [i32]) -> Result<()> {
        if !fabric_bindings::SERVER_APPLY_INTO {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.apply_into]__");
        }
        validate(Some(edits.len()), previous.len())?;
        if edits.is_empty() {
            return Ok(());
        }
        let [words, len] = input(&edits.words)?;
        let [address, count] = output(previous)?;
        self.env
            .call_method(
                self.raw,
                jni_str!("applyInto"),
                jni_sig!("(JIJI)V"),
                &[words, len, address, count],
            )?
            .v()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_must_match_in_elements() {
        for size in [0, 1, 4096, MAX_BATCH] {
            assert!(validate(Some(size), size).is_ok());
            assert!(validate(Some(size + 1), size).is_err());
            assert!(validate(Some(size), size + 1).is_err());
        }
        assert!(validate(Some(MAX_BATCH + 1), MAX_BATCH + 1).is_err());
        assert!(validate(None, 0).is_err());
    }

    #[test]
    fn span_addresses_start_at_the_selected_subslice() {
        let mut array = [10i32; 5];
        let (left, right) = array.split_at_mut(2);
        let read = left.as_ptr().expose_provenance();
        let write = right.as_mut_ptr().expose_provenance();
        let [addr, count] = input(left).unwrap();
        let [target, size] = output(right).unwrap();
        assert_eq!(addr.j().unwrap() as usize, read);
        assert_eq!(target.j().unwrap() as usize, write);
        assert_eq!(count.i().unwrap(), 2);
        assert_eq!(size.i().unwrap(), 3);
    }
}
