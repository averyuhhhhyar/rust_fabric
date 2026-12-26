//! A private development protocol. Each packet starts with a column-major
//! matrix, followed by four header words and four interleaved vertices per
//! quad. All words have native endianness. Output omits matrix and headers.
use fabric::__private::contain_unwind;
use glam::Vec4;
use jni::{
    EnvUnowned,
    elements::ReleaseMode,
    errors::{Error, ThrowRuntimeExAndDefault},
    jni_mangle,
    objects::{JByteBuffer, JClass, JIntArray},
};
use std::{cell::RefCell, slice};

const MATRIX: usize = 16;
const HEADER: usize = 4;
const COPY: i32 = 0;
const SCALAR: i32 = 1;
const VECTOR: i32 = 2;

#[derive(Clone, Copy)]
struct Shape {
    stride: usize,
    quads: usize,
}

impl Shape {
    fn new(stride: i32, quads: i32) -> Option<Self> {
        ((8..=32).contains(&stride) && (1..=256).contains(&quads)).then_some(Self {
            stride: stride as usize,
            quads: quads as usize,
        })
    }

    fn input(self) -> usize {
        MATRIX + self.quads * (HEADER + self.stride * 4)
    }

    fn output(self) -> usize {
        self.quads * self.stride * 4
    }
}

fn float(word: i32) -> f32 {
    f32::from_bits(word.cast_unsigned())
}

fn bits(value: f32) -> i32 {
    value.to_bits().cast_signed()
}

fn tint(color: i32, multiplier: i32) -> i32 {
    let mut result = 0;
    for shift in [0, 8, 16, 24] {
        let c = (color >> shift) & 255;
        let m = (multiplier >> shift) & 255;
        result |= ((c * m + 127) / 255) << shift;
    }
    result
}

fn transform(
    shape: Shape,
    packet: &[i32],
    output: &mut [i32],
    position: impl Fn(f32, f32, f32) -> [f32; 3],
) {
    let size = shape.stride * 4;
    let inputs = packet[MATRIX..].chunks_exact(HEADER + size);
    for (quad, out) in inputs.zip(output.chunks_exact_mut(size)) {
        let color = quad[0];
        let light = quad[1].cast_unsigned();
        let du = float(quad[2]);
        let dv = float(quad[3]);
        let vertices = quad[HEADER..].chunks_exact(shape.stride);
        for (v, dst) in vertices.zip(out.chunks_exact_mut(shape.stride)) {
            let xyz = position(float(v[0]), float(v[1]), float(v[2]));
            dst[..3].copy_from_slice(&xyz.map(bits));
            dst[3] = tint(v[3], color);
            dst[4] = bits(float(v[4]) * 0.5 + du);
            dst[5] = bits(float(v[5]) * 0.5 + dv);
            let levels = v[6].cast_unsigned();
            let sky = (levels >> 16).max(light >> 16);
            let block = (levels & 65535).max(light & 65535);
            dst[6] = ((sky << 16) | block).cast_signed();
            dst[7..].copy_from_slice(&v[7..]);
        }
    }
}

fn process(shape: Shape, packet: &[i32], output: &mut [i32], mode: i32) -> i32 {
    if packet.len() != shape.input() || output.len() != shape.output() {
        return -1;
    }
    match mode {
        COPY => {
            let size = shape.stride * 4;
            let inputs = packet[MATRIX..].chunks_exact(HEADER + size);
            for (quad, out) in inputs.zip(output.chunks_exact_mut(size)) {
                out.copy_from_slice(&quad[HEADER..]);
            }
        }
        SCALAR => {
            let m: [f32; MATRIX] = std::array::from_fn(|i| float(packet[i]));
            transform(shape, packet, output, |x, y, z| {
                std::array::from_fn(|i| m[i] * x + (m[4 + i] * y + (m[8 + i] * z + m[12 + i])))
            });
        }
        VECTOR => {
            let [a, b, c, d]: [Vec4; 4] = std::array::from_fn(|i| {
                Vec4::from_array(std::array::from_fn(|j| float(packet[i * 4 + j])))
            });
            transform(shape, packet, output, |x, y, z| {
                (a * x + (b * y + (c * z + d))).truncate().to_array()
            });
        }
        _ => return -1,
    }
    output.len() as i32
}

/// # Safety
/// Vertices passes two non-overlapping, 4-byte aligned, initialized ranges
/// with the declared word counts. The output is exclusively writable. Neither
/// segment can be closed or accessed elsewhere during this ordinary downcall.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bench_vertices(
    src: *const i32,
    src_words: i32,
    dst: *mut i32,
    dst_words: i32,
    stride: i32,
    quads: i32,
    mode: i32,
) -> i32 {
    let Some(shape) = Shape::new(stride, quads) else {
        return -1;
    };
    if src.is_null()
        || dst.is_null()
        || !src.is_aligned()
        || !dst.is_aligned()
        || src_words != shape.input() as i32
        || dst_words != shape.output() as i32
    {
        return -1;
    }
    contain_unwind(|| {
        // SAFETY: the private downcall owns both slices for this call only.
        let (input, output) = unsafe {
            (
                slice::from_raw_parts(src, shape.input()),
                slice::from_raw_parts_mut(dst, shape.output()),
            )
        };
        process(shape, input, output, mode)
    })
    .unwrap_or(-1)
}

thread_local! {
    static SCRATCH: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

#[jni_mangle("rustfabric.bench.Vertices")]
#[allow(clippy::too_many_arguments)]
pub fn transfer<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    packet: JIntArray<'a>,
    offset: i32,
    dst: JByteBuffer<'a>,
    stride: i32,
    quads: i32,
    mode: i32,
    region: bool,
) -> i32 {
    env.with_env(|env| {
        let shape = Shape::new(stride, quads).ok_or(Error::IndexOutOfBounds)?;
        let offset = usize::try_from(offset).map_err(|_| Error::IndexOutOfBounds)?;
        if offset + shape.input() > packet.len(env)?
            || env.get_direct_buffer_capacity(&dst)? != shape.output() * 4
        {
            return Err(Error::IndexOutOfBounds);
        }
        let ptr = env.get_direct_buffer_address(&dst)?.cast::<i32>();
        if !ptr.is_aligned() {
            return Err(Error::IndexOutOfBounds);
        }
        // SAFETY: the Java caller exclusively lends its initialized direct
        // output. It is disjoint from the heap input and never retained.
        let out = unsafe { slice::from_raw_parts_mut(ptr, shape.output()) };
        if region {
            SCRATCH.with_borrow_mut(|buffer| {
                buffer.resize(shape.input(), 0);
                packet.get_region(env, offset as i32, buffer)?;
                Ok(process(shape, buffer, out, mode))
            })
        } else {
            // SAFETY: the single measuring thread owns the source array and
            // never calls back into Java while the element guard is live.
            let words = unsafe { packet.get_elements(env, ReleaseMode::NoCopyBack)? };
            Ok(process(
                shape,
                &words[offset..offset + shape.input()],
                out,
                mode,
            ))
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_truncation() {
        for (stride, count) in [(7, 1), (33, 4), (9, 0), (8, 257)] {
            assert!(Shape::new(stride, count).is_none());
        }
        let shape = Shape::new(8, 1).unwrap();
        let mut out = vec![3; shape.output()];
        assert_eq!(process(shape, &[], &mut out, COPY), -1);
        assert!(out.iter().all(|&x| x == 3));
    }

    #[test]
    fn transforms_preserve_extra_words_and_agree_for_odd_strides() {
        for stride in 8..=32 {
            let shape = Shape::new(stride, 3).unwrap();
            let mut input = vec![0; shape.input()];
            for (i, word) in input[..MATRIX].iter_mut().enumerate() {
                *word = bits((i as f32 - 7.0) / 8.0);
            }
            let width = HEADER + shape.stride * 4;
            for quad in input[MATRIX..].chunks_exact_mut(width) {
                quad[0] = -1;
                quad[1] = 0x00100020;
                for vertex in quad[HEADER..].chunks_exact_mut(shape.stride) {
                    vertex[..7].copy_from_slice(&[
                        bits(1.0),
                        bits(-3.5),
                        bits(0.125),
                        -871,
                        bits(0.5),
                        bits(0.0),
                        0x00300000,
                    ]);
                    vertex[7..].fill(0x7fc00123);
                }
            }
            let mut scalars = vec![0; shape.output()];
            let mut vectors = vec![0; shape.output()];
            assert_eq!(
                process(shape, &input, &mut scalars, SCALAR),
                scalars.len() as i32
            );
            assert_eq!(
                process(shape, &input, &mut vectors, VECTOR),
                vectors.len() as i32
            );
            assert_eq!(scalars, vectors);
            for v in scalars.chunks_exact(shape.stride) {
                assert_eq!(v[3], -871);
                assert_eq!(v[6], 0x00300020);
                assert!(v[7..].iter().all(|&x| x == 0x7fc00123));
            }
        }
    }
}
