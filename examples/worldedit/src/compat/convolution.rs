// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typed JVM entries for WorldEdit's height maps. Kernel coefficients and
//! dimensions are Java-owned. Borrow them for one call and fill its output.

use crate::math::convolution::{HeightMapFilter, write_kernel};

#[fabric::java_export(class = "dev.rustfabric.worldedit.Convolution", abi = "panama")]
fn kernel(radius: i32, gaussian: bool, sigma: f64, output: &mut [f32]) -> bool {
    // WorldEdit sizes generated Java arrays with a wrapping int product.
    // Linear kernels only fill the allocated cells. Gaussian kernels index
    // the full square, so reject truncated storage before entering the loop.
    let width = radius.wrapping_mul(2).wrapping_add(1);
    if usize::try_from(width.wrapping_mul(width)).ok() != Some(output.len()) {
        return false;
    }
    if !gaussian {
        output.fill(1.0 / output.len() as f32);
        return true;
    }
    if radius < 0 && radius != i32::MIN {
        // No samples are accumulated, so stock normalizes zero by zero.
        output.fill(f32::NAN);
        return true;
    }
    // In Java -Integer.MIN_VALUE == Integer.MIN_VALUE. Both loops run once.
    usize::try_from(radius.max(0))
        .ok()
        .and_then(|radius| write_kernel(radius, Some(sigma), output))
        .is_some()
}

fn borrowed(weights: &[f32], stride: i32) -> Option<HeightMapFilter<'_>> {
    HeightMapFilter::from_rows(usize::try_from(stride).ok()?, weights)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.Convolution", abi = "panama")]
fn filter(
    weights: &[f32],
    stride: i32,
    input: &[f32],
    width: i32,
    height: i32,
    offset: f32,
    output: &mut [f32],
) -> bool {
    borrowed(weights, stride)
        .and_then(|filter| {
            filter.filter_into(
                input,
                width.try_into().ok()?,
                height.try_into().ok()?,
                offset,
                output,
            )
        })
        .is_some()
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.Convolution", abi = "panama")]
fn blocks(
    weights: &[f32],
    stride: i32,
    input: &[i32],
    width: i32,
    height: i32,
    offset: f32,
    output: &mut [i32],
) -> bool {
    borrowed(weights, stride)
        .and_then(|filter| {
            filter.filter_blocks_into(
                input,
                width.try_into().ok()?,
                height.try_into().ok()?,
                offset,
                output,
            )
        })
        .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_destinations_are_untouched() {
        let mut output = [7.0; 3];
        assert!(!kernel(1, false, 1.0, &mut output));
        assert!(!kernel(-1, true, 1.0, &mut output));
        assert!(!filter(
            &[1.0],
            1,
            &[0.0; 3],
            65_536,
            65_536,
            0.5,
            &mut output
        ));
        assert_eq!(output, [7.0; 3]);
    }
}
