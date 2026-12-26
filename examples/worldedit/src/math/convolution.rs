// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Height-map convolution in WorldEdit's row-major order.

#[derive(Clone, Debug)]
pub struct Kernel {
    width: usize,
    height: usize,
    weights: Vec<f32>,
}

fn area(width: usize, height: usize) -> Option<usize> {
    let length = width.checked_mul(height)?;
    // Both supported element types occupy four bytes. Check the byte
    // bound on a Rust slice as well as the element bound on Java arrays.
    let bytes = length.checked_mul(size_of::<f32>())?;
    (width != 0 && height != 0 && i32::try_from(length).is_ok() && isize::try_from(bytes).is_ok())
        .then_some(length)
}

impl Kernel {
    /// Ignore trailing coefficients, as in the Java constructor.
    pub fn new(width: usize, height: usize, weights: &[f32]) -> Option<Self> {
        let data = weights.get(..area(width, height)?)?;
        Some(Self {
            width,
            height,
            weights: data.to_vec(),
        })
    }

    fn square(radius: usize) -> Option<Self> {
        let width = radius.checked_mul(2)?.checked_add(1)?;
        let size = area(width, width)?;
        let mut weights = Vec::new();
        weights.try_reserve_exact(size).ok()?;
        weights.resize(size, 0.0);
        Some(Self {
            width,
            height: width,
            weights,
        })
    }

    pub fn linear(radius: usize) -> Option<Self> {
        let mut kernel = Self::square(radius)?;
        write_kernel(radius, None, &mut kernel.weights)?;
        Some(kernel)
    }

    pub fn gaussian(radius: usize, sigma: f64) -> Option<Self> {
        let variance = 2.0 * sigma * sigma;
        if variance == 0.0 || !(std::f64::consts::PI * variance).is_finite() {
            return None;
        }
        let mut kernel = Self::square(radius)?;
        write_kernel(radius, Some(sigma), &mut kernel.weights)?;
        kernel
            .weights
            .iter()
            .all(|weight| weight.is_finite())
            .then_some(kernel)
    }

    pub fn weights(&self) -> &[f32] {
        &self.weights
    }
    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
}

/// Fill a linear (no sigma) or Gaussian square. The JVM supports
/// non-finite coefficients. The ordinary Rust constructor rejects them.
pub(crate) fn write_kernel(radius: usize, sigma: Option<f64>, output: &mut [f32]) -> Option<()> {
    let width = radius.checked_mul(2)?.checked_add(1)?;
    if area(width, width)? != output.len() {
        return None;
    }
    let Some(sigma) = sigma else {
        output.fill(1.0 / output.len() as f32);
        return Some(());
    };
    let variance = 2.0 * sigma * sigma;
    let divisor = std::f64::consts::PI * variance;
    // Java computes each coefficient in double precision and accumulates
    // in float. Reassociating this sum can change the resulting blocks.
    let mut sum = 0.0_f32;
    for (z, row) in output.chunks_exact_mut(width).enumerate() {
        let dz = z.abs_diff(radius) as f64;
        for (x, value) in row.iter_mut().enumerate() {
            let dx = x.abs_diff(radius) as f64;
            *value = ((-(dx * dx + dz * dz) / variance).exp() / divisor) as f32;
            sum += *value;
        }
    }
    for value in output {
        *value /= sum;
    }
    Some(())
}

pub struct HeightMapFilter<'a> {
    stride: usize,
    weights: &'a [f32],
}

impl<'a> HeightMapFilter<'a> {
    pub const fn new(kernel: &'a Kernel) -> Self {
        Self {
            stride: kernel.width,
            weights: kernel.weights.as_slice(),
        }
    }

    /// A rectangular kernel already supplied by a Java caller. The public
    /// constructor can represent zero cells, which contribute only the offset.
    pub(crate) fn from_rows(stride: usize, weights: &'a [f32]) -> Option<Self> {
        if stride == 0 && !weights.is_empty() {
            return None;
        }
        let stride = stride.max(1);
        weights
            .len()
            .is_multiple_of(stride)
            .then_some(Self { stride, weights })
    }

    pub fn filter(
        &self,
        data: &[f32],
        width: usize,
        height: usize,
        offset: f32,
    ) -> Option<Vec<f32>> {
        data.get(..area(width, height)?)?;
        let mut output = vec![0.0; data.len()];
        self.filter_into(data, width, height, offset, &mut output)?;
        Some(output)
    }

    pub(crate) fn filter_into(
        &self,
        data: &[f32],
        width: usize,
        height: usize,
        offset: f32,
        output: &mut [f32],
    ) -> Option<()> {
        self.apply(
            data,
            (width, height),
            offset,
            output,
            |value| value,
            |value| value,
        )
    }

    /// Pass 0.5 for WorldEdit's default nearest-block smoothing.
    pub fn filter_blocks(
        &self,
        data: &[i32],
        width: usize,
        height: usize,
        offset: f32,
    ) -> Option<Vec<i32>> {
        data.get(..area(width, height)?)?;
        let mut output = vec![0; data.len()];
        self.filter_blocks_into(data, width, height, offset, &mut output)?;
        Some(output)
    }

    pub(crate) fn filter_blocks_into(
        &self,
        data: &[i32],
        width: usize,
        height: usize,
        offset: f32,
        output: &mut [i32],
    ) -> Option<()> {
        self.apply(
            data,
            (width, height),
            offset,
            output,
            |value| value as f32,
            |value| value.floor() as i32,
        )
    }

    fn apply<T: Copy + Default>(
        &self,
        data: &[T],
        (width, height): (usize, usize),
        offset: f32,
        output: &mut [T],
        sample: impl Fn(T) -> f32,
        convert: impl Fn(f32) -> T,
    ) -> Option<()> {
        let len = area(width, height)?;
        let input = data.get(..len)?;
        if output.len() != data.len() {
            return None;
        }
        output[len..].fill(T::default());
        let origin_x = (self.stride - 1) / 2;
        let origin_z = (self.weights.len() / self.stride).saturating_sub(1) / 2;
        for (z, row) in output[..len].chunks_exact_mut(width).enumerate() {
            for (x, result) in row.iter_mut().enumerate() {
                let mut sum = 0.0_f32;
                for (kz, weights) in self.weights.chunks_exact(self.stride).enumerate() {
                    let base = source(z, kz, origin_z, height) * width;
                    for (kx, &weight) in weights.iter().enumerate() {
                        if weight != 0.0 {
                            let index = base + source(x, kx, origin_x, width);
                            sum += weight * sample(input[index]);
                        }
                    }
                }
                *result = convert(sum + offset);
            }
        }
        Some(())
    }
}

// Outside the grid, the sampled axis falls back to the current cell, even
// for kernels wider than three. Clamping to the nearest edge is different.
fn source(center: usize, index: usize, origin: usize, size: usize) -> usize {
    (center + index)
        .checked_sub(origin)
        .filter(|&i| i < size)
        .unwrap_or(center)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernels_preserve_flat_height_and_extra_capacity() {
        for radius in [1, 2, 5, 10] {
            for kernel in [
                Kernel::linear(radius),
                Kernel::gaussian(radius, 1.0),
                Kernel::gaussian(radius, 5.0),
            ] {
                let kernel = kernel.unwrap();
                assert!(kernel.weights().iter().all(|&w| w >= 0.0));
                assert!((kernel.weights().iter().sum::<f32>() - 1.0).abs() < 0.01);
                let filter = HeightMapFilter::new(&kernel);
                for value in [-25.0, -10.0, 0.0, 10.0, 25.0] {
                    let out = filter.filter(&[value; 81], 1, 1, 0.0).unwrap();
                    assert!((out[0] - value).abs() < 0.05);
                    assert_eq!(out[1..], [0.0; 80]);
                }
            }
        }
    }

    #[test]
    fn off_grid_and_asymmetric_samples_respect_worldedit_origin() {
        let kernel = Kernel::new(5, 1, &[1., 0., 0., 0., 0., 99.]).unwrap();
        let out = HeightMapFilter::new(&kernel)
            .filter_blocks(&[-2, 5, 11, 8], 4, 1, 0.5)
            .unwrap();
        assert_eq!(out, [-2, 5, -2, 5]);
        let shift = Kernel::new(2, 2, &[0., 0., 0., 0.5]).unwrap();
        let out = HeightMapFilter::new(&shift)
            .filter_blocks(&[0, 1, 2, -3], 2, 2, 0.0)
            .unwrap();
        assert_eq!(out, [-2; 4]);
    }

    #[test]
    fn rejects_impossible_dimensions_and_sources() {
        assert!(area(usize::MAX, 2).is_none());
        assert!(area(usize::MAX / 2, 1).is_none());
        assert!(area(65_536, 65_536).is_none());
        assert!(area(46_341, 46_341).is_none());
        assert!(Kernel::linear(usize::MAX).is_none());
        assert!(Kernel::gaussian(1, 0.0).is_none());
        assert!(Kernel::new(3, 4, &[1.; 11]).is_none());
        let kernel = Kernel::linear(0).unwrap();
        assert!(
            HeightMapFilter::new(&kernel)
                .filter(&[1.], 2, 1, 0.0)
                .is_none()
        );
    }

    #[test]
    fn borrowed_and_owned_kernels_agree_without_temporary_output_buffers() {
        let original = Kernel::gaussian(2, 1.5).unwrap();
        let mut weights = [0.0; 25];
        write_kernel(2, Some(1.5), &mut weights).unwrap();
        assert_eq!(weights, original.weights());
        let borrowed = HeightMapFilter::from_rows(5, &weights).unwrap();
        let input = [-28, -1, 37, 5, -6, i32::MIN, 9];
        let mut output = [9; 7];
        borrowed
            .filter_blocks_into(&input, 2, 3, 0.5, &mut output)
            .unwrap();
        assert_eq!(
            HeightMapFilter::new(&original)
                .filter_blocks(&input, 2, 3, 0.5)
                .unwrap(),
            output
        );
        assert_eq!(output[6], 0);
        assert!(HeightMapFilter::from_rows(0, &weights).is_none());
        assert!(HeightMapFilter::from_rows(4, &weights).is_none());
        assert!(HeightMapFilter::from_rows(0, &[]).is_some());
    }

    #[test]
    fn invalid_shapes_leave_destination_unchanged() {
        let mut dst = [9.0; 3];
        assert!(write_kernel(1, None, &mut dst).is_none());
        let kernel = Kernel::linear(0).unwrap();
        let filter = HeightMapFilter::new(&kernel);
        assert!(filter.filter_into(&[1.0; 4], 1, 2, 0.5, &mut dst).is_none());
        assert!(filter.filter_into(&[1.0; 3], 3, 2, 0.5, &mut dst).is_none());
        assert_eq!(dst, [9.0; 3]);
    }
}
