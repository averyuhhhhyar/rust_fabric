//! Public methods generated for both ordinary arrays and confined segments.
#[fabric::java_export(class = "dev.example.Mesh", abi = "panama", segments = "copy")]
fn copy(src: &[u8], dst: &mut [u8], count: i32, stride: i32) {
    let bytes = usize::try_from(i64::from(count) * i64::from(stride)).unwrap();
    dst[..bytes].copy_from_slice(&src[..bytes]);
}

#[fabric::java_export(class = "dev.example.Mesh", abi = "panama", segments = "accumulate")]
fn accumulate(a: &[i32], b: &[i32], target: &mut [i32]) -> i64 {
    assert_eq!(a.len(), target.len());
    assert_eq!(b.len(), target.len());
    let mut sum = 0;
    for ((dst, x), y) in target.iter_mut().zip(a).zip(b) {
        *dst = dst.wrapping_add(*x).wrapping_sub(*y);
        sum += i64::from(*dst);
    }
    sum
}

#[fabric::java_export(class = "dev.example.Mesh", abi = "panama", segments = "fill")]
fn fill(out: &mut [i32], value: i32) {
    out.fill(value);
}

#[fabric::java_export(class = "dev.example.Mesh", abi = "panama", segments = "mutate")]
fn mutate(
    byte: &mut [i8],
    short: &mut [i16],
    char_: &mut [u16],
    long: &mut [i64],
    float: &mut [f32],
    double: &mut [f64],
) {
    byte[0] = -53;
    short[0] = -1234;
    char_[0] = 0xd83d;
    long[0] = i64::MIN;
    float[0] = -1.5;
    double[0] = f64::MAX;
}

#[fabric::java_export(class = "dev.example.Mesh", abi = "panama")]
fn ordinary(out: &mut [i32]) {
    out[0] = 7;
    panic!("expected panic after array write");
}
