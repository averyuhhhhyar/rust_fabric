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

// Cover mixed writable UTF-16 and integer windows with primitive flags.
// Negative mod results are distinct from a failing downcall status.
#[fabric::java_export(class = "dev.example.TextWindows", abi = "panama")]
fn read(text: &mut [u16], records: &mut [i32], last: bool, completions: bool) -> i32 {
    if text.is_empty() || records.len() < 2 {
        return -2;
    }
    text.reverse();
    records[0] = i32::try_from(text.len()).unwrap();
    records[1] = i32::from(last) + 2 * i32::from(completions);
    assert!(last || completions, "expected panic after both writes");
    -3
}

#[fabric::java_export(class = "dev.example.TextWindows", abi = "panama")]
fn encode(input: &[u16], output: &mut [u16], delimiter: i32) -> i32 {
    if output.len() < input.len() {
        return -1;
    }
    output[..input.len()].copy_from_slice(input);
    delimiter
}
