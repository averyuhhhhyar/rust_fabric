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
    (width != 0 && height != 0 && i32::try_from(length).is_ok()).then_some(length)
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
        let weight = 1.0 / kernel.weights.len() as f32;
        kernel.weights.fill(weight);
        Some(kernel)
    }

    pub fn gaussian(radius: usize, sigma: f64) -> Option<Self> {
        let variance = 2.0 * sigma * sigma;
        let divisor = std::f64::consts::PI * variance;
        if variance == 0.0 || !divisor.is_finite() {
            return None;
        }
        let mut kernel = Self::square(radius)?;
        // Java forms each coefficient in double precision, then normalizes
        // using a float accumulator. Reassociating the sum can change blocks.
        let mut sum = 0.0_f32;
        for (z, row) in kernel.weights.chunks_exact_mut(kernel.width).enumerate() {
            let dz = z.abs_diff(radius) as f64;
            for (x, value) in row.iter_mut().enumerate() {
                let dx = x.abs_diff(radius) as f64;
                *value = ((-(dx * dx + dz * dz) / variance).exp() / divisor) as f32;
                sum += *value;
            }
        }
        if sum == 0.0 || !sum.is_finite() {
            return None;
        }
        for value in &mut kernel.weights {
            *value /= sum;
        }
        Some(kernel)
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

pub struct HeightMapFilter<'a> {
    kernel: &'a Kernel,
}

impl<'a> HeightMapFilter<'a> {
    pub const fn new(kernel: &'a Kernel) -> Self {
        Self { kernel }
    }

    pub fn filter(
        &self,
        data: &[f32],
        width: usize,
        height: usize,
        offset: f32,
    ) -> Option<Vec<f32>> {
        self.apply(data, (width, height), offset, |value| value, |value| value)
    }

    /// Pass 0.5 for WorldEdit's default nearest-block smoothing.
    pub fn filter_blocks(
        &self,
        data: &[i32],
        width: usize,
        height: usize,
        offset: f32,
    ) -> Option<Vec<i32>> {
        self.apply(
            data,
            (width, height),
            offset,
            |value| value as f32,
            |value| value.floor() as i32,
        )
    }

    fn apply<T: Copy + Default>(
        &self,
        data: &[T],
        (width, height): (usize, usize),
        offset: f32,
        sample: impl Fn(T) -> f32,
        convert: impl Fn(f32) -> T,
    ) -> Option<Vec<T>> {
        let len = area(width, height)?;
        let input = data.get(..len)?;
        let mut output = vec![T::default(); data.len()];
        let kernel = self.kernel;
        let origin_x = (kernel.width - 1) / 2;
        let origin_z = (kernel.height - 1) / 2;
        for (z, row) in output[..len].chunks_exact_mut(width).enumerate() {
            for (x, result) in row.iter_mut().enumerate() {
                let mut sum = 0.0_f32;
                for (kz, weights) in kernel.weights.chunks_exact(kernel.width).enumerate() {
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
        Some(output)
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
}
