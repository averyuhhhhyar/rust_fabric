//! Reflection controls using the same jni-rs ID cache as generated bindings.
//! Only the bootstrap Point class is retained. Objects stay in one JNI frame.
use jni::{EnvUnowned, errors::ThrowRuntimeExAndDefault, jni_mangle, objects::JClass};

jni::bind_java_type! {
    pub Point => "java.awt.Point",
    fields { x: jint, },
    methods {
        fn get_x { name = "getX", sig = () -> jdouble, },
    },
}

#[jni_mangle("rustfabric.bench.Access")]
pub fn coordinate<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, point: Point<'a>) -> f64 {
    env.with_env(|env| point.get_x(env))
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[jni_mangle("rustfabric.bench.Access")]
pub fn exchange<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    destination: Point<'a>,
    value: i32,
    source: Point<'a>,
) -> i32 {
    env.with_env(|env| {
        destination.set_x(env, value)?;
        source.x(env)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
