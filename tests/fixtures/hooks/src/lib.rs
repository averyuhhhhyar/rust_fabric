use fabric::{
    Result,
    java::{JObject, JString, Java, string_from_utf16},
    prelude::*,
};
use std::sync::atomic::{AtomicBool, Ordering};

#[fabric::init(id = "rustfabric_hooks")]
pub struct Hooks;
static PRELAUNCHED: AtomicBool = AtomicBool::new(false);
impl PreLaunchEntrypoint for Hooks {
    fn on_pre_launch() {
        PRELAUNCHED.store(true, Ordering::Release);
    }
}
impl ModInitializer for Hooks {
    fn on_initialize() {
        assert!(PRELAUNCHED.load(Ordering::Acquire));
        println!("rf_hooks:early");
    }
}

#[fabric::java_export(class = "dev.example.Calculator", name = "sum")]
fn sum(a: i32, b: i32) -> i32 {
    a.wrapping_add(b)
}

#[fabric::java_export(class = "dev.example.Calculator", name = "sum")]
fn wide(a: i64, b: i64) -> i64 {
    a.wrapping_add(b)
}

#[fabric::java_export(class = "dev.example.Calculator", name = "echo")]
fn echo(value: String) -> String {
    format!("Rust {value}")
}

#[fabric::java_export(class = "dev.example.Calculator", name = "identity")]
fn identity(value: JString<'_>) -> JString<'_> {
    value
}

#[fabric::java_method(class = "java.lang.String", name = "concat", kind = "virtual")]
fn concat_units<'a>(
    java: &mut Java<'_, 'a>,
    receiver: &JObject<'a>,
    suffix: &JString<'a>,
) -> Result<JString<'a>> {
}

#[fabric::java_export(class = "dev.example.Calculator", name = "join")]
fn join<'a>(java: &mut Java<'_, 'a>, left: JString<'a>, right: JString<'a>) -> Result<JString<'a>> {
    concat_units(java, &left, &right)
}

#[fabric::java_export(class = "dev.example.Calculator", name = "codeUnit")]
fn code_unit<'a>(java: &mut Java<'_, 'a>, value: u16) -> Result<JString<'a>> {
    string_from_utf16(java.env, &[value])
}

#[fabric::java_method(
    class = "java.util.Arrays",
    name = "asList",
    descriptor = "([Ljava/lang/Object;)Ljava/util/List;"
)]
fn as_list<'a>(java: &mut Java<'_, 'a>, values: &JObject<'a>) -> Result<JObject<'a>> {}

#[fabric::java_export(class = "dev.example.Calculator", name = "listView")]
fn list_view<'a>(java: &mut Java<'_, 'a>, values: JObject<'a>) -> Result<JObject<'a>> {
    as_list(java, &values)
}

#[fabric::java_method(
    class = "java.util.stream.IntStream",
    name = "of",
    descriptor = "([I)Ljava/util/stream/IntStream;"
)]
fn int_stream<'a>(java: &mut Java<'_, 'a>, values: &JObject<'a>) -> Result<JObject<'a>> {}

#[fabric::java_export(class = "dev.example.Calculator", name = "stream")]
fn stream<'a>(java: &mut Java<'_, 'a>, values: JObject<'a>) -> Result<JObject<'a>> {
    int_stream(java, &values)
}

#[fabric::java_method(class = "java.lang.Math", name = "abs")]
fn abs(java: &mut Java, value: i32) -> Result<i32> {}
#[fabric::java_method(class = "java.awt.Point", kind = "constructor")]
fn point<'a>(java: &mut Java<'_, 'a>, x: i32, y: i32) -> Result<JObject<'a>> {}
#[fabric::java_method(class = "java.awt.Point", kind = "get", name = "x")]
fn get_x(java: &mut Java, point: &JObject) -> Result<i32> {}
#[fabric::java_method(class = "java.awt.Point", kind = "set", name = "x")]
fn set_x(java: &mut Java, point: &JObject, x: i32) -> Result<()> {}
#[fabric::java_method(class = "java.awt.Point", kind = "virtual", name = "getX")]
fn get_x_double(java: &mut Java, point: &JObject) -> Result<f64> {}
#[fabric::java_method(class = "java.lang.Integer", kind = "get_static", name = "MAX_VALUE")]
fn int_max(java: &mut Java) -> Result<i32> {}
#[fabric::java_method(class = "java.lang.String", name = "valueOf")]
fn as_string(java: &mut Java, x: i32) -> Result<String> {}

#[fabric::java_export(class = "dev.example.Calculator", name = "label")]
fn label(java: &mut Java, prefix: String, value: i32, suffix: String) -> Result<String> {
    Ok(format!("{prefix}{}{suffix}", as_string(java, value)?))
}

#[fabric::java_method(class = "java.lang.String", name = "concat", kind = "virtual")]
fn concat(java: &mut Java, s: &JObject, tail: &str) -> Result<String> {}
#[fabric::java_method(class = "dev.missing.NotLinked", name = "unused")]
pub fn unused(java: &mut Java, value: i32) -> Result<i32> {}

#[fabric::java_export(class = "dev.example.Calculator", name = "roundTrip")]
fn round_trip(java: &mut Java, x: i32) -> Result<i32> {
    let p = point(java, 3, 4)?;
    assert_eq!(get_x(java, &p)?, 3);
    let v = abs(java, x)?;
    set_x(java, &p, v)?;
    assert_eq!(get_x_double(java, &p)?, f64::from(v));
    assert_eq!(int_max(java)?, i32::MAX);
    assert_eq!(as_string(java, v)?, v.to_string());
    let text = java.env.new_string("hé😀")?;
    assert_eq!(concat(java, &text, "世界")?, "hé😀世界");
    get_x(java, &p)
}
#[fabric::java_export(class = "dev.example.Calculator", name = "panicTest")]
fn panic_test() -> i32 {
    panic!("caught inside the JNI boundary")
}

#[fabric::java_export(class = "dev.example.Calculator", abi = "panama")]
fn product(a: i32, b: i32) -> i64 {
    i64::from(a) * i64::from(b)
}

#[fabric::java_export(class = "dev.example.Calculator", abi = "panama")]
fn positive(enabled: bool, value: f64) -> bool {
    enabled && value > 0.0
}

#[fabric::java_export(class = "dev.example.Calculator", abi = "panama")]
fn require(ok: bool) {
    assert!(ok);
}

#[fabric::java_export(class = "dev.example.Calculator", abi = "panama")]
fn answer() -> i32 {
    42
}

#[fabric::java_export(class = "dev.example.Calculator", abi = "panama")]
fn batch(values: &[i32], bias: i64, suffix: &[i8]) -> i64 {
    bias + values.iter().copied().map(i64::from).sum::<i64>()
        + suffix.iter().copied().map(i64::from).sum::<i64>()
}

#[fabric::mixin(
    class = "net.minecraft.util.Mth",
    method = "square(I)I",
    kind = "modify_return"
)]
fn square_return(value: i32) -> i32 {
    if value == 15129 { 12345 } else { value }
}
#[fabric::mixin(class = "net.minecraft.util.Mth", method = "square(I)I")]
fn before_square(value: i32) {
    if value == 123 {
        println!("rf_hooks:injected");
    }
}

mod segments;
