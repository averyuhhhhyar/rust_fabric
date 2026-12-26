//! Tiny stand-in for a generated JVM adapter. The first two arguments at
//! each entry are supplied by the VM, including the real declaring class.
use fabric::{
    adapters::{self, Argument, Object, Site, sys},
    prelude::*,
};

#[fabric::init(id = "adapters", group = "dev.example")]
pub struct Adapters;

impl ModInitializer for Adapters {
    fn on_initialize() {}
}

#[unsafe(export_name = "Java_dev_example_adapters_Probe_typed")]
unsafe extern "system" fn typed<'j>(
    env: *mut sys::JNIEnv,
    class: sys::jclass,
    input: Object<'j>,
    offset: i32,
) {
    // SAFETY: Probe.typed has descriptor ([II)V. Java enforces the exact
    // int[] type before this entry, including calls made via reflection.
    unsafe {
        adapters::boundary(env, class, Object::NULL, |j| {
            let array = j.declared_array::<i32>(input)?;
            if offset == i32::MIN {
                j.instance_of(input, c"bad/\xff")?;
                panic!("accepted a malformed class name");
            }
            let mut pair = [0; 2];
            if let Err(error) = array.read(offset, &mut pair) {
                // No further operation may re-enter the JVM or displace
                // the original pending bounds exception before take().
                assert!(array.write(0, &[99]).is_err());
                assert!(j.ints(&pair).is_err());
                assert!(!j.same(input, input));
                let exception = j.take(error);
                assert!(j.same(input, input));
                assert!(j.instance_of(exception, c"java/lang/ArrayIndexOutOfBoundsException")?);
                return Err(j.raise(exception));
            }
            pair.swap(0, 1);
            array.write(offset, &pair)
        })
    }
}

#[unsafe(export_name = "Java_dev_example_adapters_Probe_run")]
unsafe extern "system" fn run<'j>(
    env: *mut sys::JNIEnv,
    class: sys::jclass,
    receiver: Object<'j>,
    data: Object<'j>,
    offset: i32,
    value: i32,
) -> Object<'j> {
    static STATIC: Site = Site::new();
    static INSTANCE: Site = Site::new();
    // SAFETY: Probe.run supplies the exact native declaration in this frame.
    unsafe {
        adapters::boundary(env, class, receiver, |j| {
            let mut pair = [0; 2];
            j.read_ints(data, offset, &mut pair)?;
            let (site, name) = if receiver.is_null() {
                (&STATIC, c"triple")
            } else {
                (&INSTANCE, c"add")
            };
            // Each cache belongs to exactly one method declared by Probe.
            let result = j.invoke::<i32>(Some(site), name, c"(I)I", &[value.value()]);
            let delta = match result {
                Ok(delta) => delta,
                Err(thrown) => {
                    let exception = j.take(thrown);
                    if j.instance_of(exception, c"java/lang/ArithmeticException")? {
                        return Err(j.raise(exception));
                    }
                    if !j.instance_of(exception, c"java/lang/IllegalArgumentException")? {
                        return Err(j.raise(exception));
                    }
                    -1
                }
            };
            pair[0] = pair[0].wrapping_add(delta);
            pair[1] = pair[1].wrapping_sub(delta);
            j.write_ints(data, offset, &pair)?;
            j.ints(&pair)
        })
    }
}

#[unsafe(export_name = "Java_dev_example_adapters_Probe_regions")]
unsafe extern "system" fn regions<'j>(
    env: *mut sys::JNIEnv,
    class: sys::jclass,
    input: Object<'j>,
) {
    // SAFETY: Probe.regions supplies a JNI local or null as its parameter.
    unsafe {
        adapters::boundary(env, class, Object::NULL, |j| {
            if input.is_null() {
                panic!("fixture panic");
            }
            macro_rules! check {
                ($create:ident, $read:ident, $write:ident, $a:expr, $b:expr) => {{
                    let array = j.$create(&[$a, $b])?;
                    let mut out = [$a, $a];
                    j.$read(array, 0, &mut out)?;
                    assert_eq!(out, [$a, $b]);
                    j.$write(array, 1, &[$a])?;
                    j.$read(array, 0, &mut out)?;
                    assert_eq!(out, [$a, $a]);
                    j.$read(array, 2, &mut [])?;
                    j.$write(array, 2, &[])?;
                }};
            }
            check!(bytes, read_bytes, write_bytes, i8::MIN, i8::MAX);
            check!(chars, read_chars, write_chars, 0u16, 0xd800u16);
            check!(shorts, read_shorts, write_shorts, i16::MIN, i16::MAX);
            check!(longs, read_longs, write_longs, i64::MIN, i64::MAX);
            check!(
                floats,
                read_floats,
                write_floats,
                f32::INFINITY,
                f32::MIN_POSITIVE
            );
            check!(
                doubles,
                read_doubles,
                write_doubles,
                f64::NEG_INFINITY,
                f64::MAX
            );
            assert!(!j.same(input, Object::NULL));
            j.write_bytes(input, 0, &[42])
        })
    }
}
