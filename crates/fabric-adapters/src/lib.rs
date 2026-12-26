//! Low-level support for generated JVM adapters. Prefer the typed Fabric
//! bindings or `#[fabric::java_method]` for handwritten code.
//!
//! Every native call owns a JVM local frame. References are invariant over
//! its lifetime, non-owning, and cannot be sent to another thread.
//!
//! ```compile_fail
//! fn send<'a>(value: fabric_adapters::Object<'a>) {
//!     std::thread::scope(|s| { s.spawn(move || drop(value)); });
//! }
//! ```
pub use jni_sys as sys;
use std::{
    cell::Cell,
    ffi::CStr,
    marker::PhantomData,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    sync::atomic::{AtomicPtr, Ordering},
};
use sys::{JNIEnv, jclass, jmethodID, jobject, jvalue};

/// The VM owns a pending throwable. No other calls are permitted until
/// returning to Java, or retrieving the exception at a generated catch site.
///
/// ```compile_fail
/// fn send(value: fabric_adapters::Thrown) {
///     std::thread::spawn(move || drop(value));
/// }
/// ```
#[derive(Debug)]
#[must_use = "propagate the exception or catch it with Context::take"]
pub struct Thrown(PhantomData<*mut ()>);
pub type Result<T> = std::result::Result<T, Thrown>;

#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct Object<'frame>(jobject, PhantomData<fn(&'frame ()) -> &'frame ()>);

impl Default for Object<'_> {
    fn default() -> Self {
        Self::NULL
    }
}
impl Object<'_> {
    pub const NULL: Self = Self(ptr::null_mut(), PhantomData);
    pub fn is_null(self) -> bool {
        self.0.is_null()
    }
}

/// Pack the exact Java primitive type or an object reference.
pub trait Argument {
    fn value(self) -> jvalue;
}
impl Argument for Object<'_> {
    fn value(self) -> jvalue {
        jvalue { l: self.0 }
    }
}

/// Cache per native call site. The declaring class is loaded by the same
/// loader as the native library, and must remain live for the library lifetime.
pub struct Site(AtomicPtr<sys::_jmethodID>);
impl Site {
    pub const fn new() -> Self {
        Self(AtomicPtr::new(ptr::null_mut()))
    }
}
impl Default for Site {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Context<'frame> {
    env: *mut JNIEnv,
    class: jclass,
    pending: Cell<bool>,
    pub receiver: Object<'frame>,
}

/// A primitive array tied to the calling JVM frame. Region copies retain
/// normal JVM bounds checks and never pin the heap across another call.
pub struct PrimitiveArray<'ctx, 'frame, T> {
    context: &'ctx Context<'frame>,
    object: Object<'frame>,
    element: PhantomData<T>,
}

impl<'frame> Context<'frame> {
    #[inline]
    fn functions(&self) -> &sys::JNINativeInterface__1_6 {
        // SAFETY: boundary supplies the current thread's live JDK 25 table,
        // which includes the complete JNI 1.6 prefix.
        unsafe { &(**self.env).v1_6 }
    }
    #[cold]
    fn thrown(&self) -> Thrown {
        self.pending.set(true);
        Thrown(PhantomData)
    }

    #[inline]
    fn ready(&self) -> Result<()> {
        if self.pending.get() {
            Err(self.thrown())
        } else {
            Ok(())
        }
    }

    #[inline]
    fn checked<R>(&self, value: R) -> Result<R> {
        // SAFETY: ExceptionCheck is valid with or without a pending exception.
        if unsafe { (self.functions().ExceptionCheck)(self.env) } {
            Err(self.thrown())
        } else {
            Ok(value)
        }
    }

    /// Remove the pending throwable for a catch or finally block.
    pub fn take(&self, _: Thrown) -> Object<'frame> {
        // SAFETY: both calls are valid with an exception pending. The local
        // reference to the throwable outlives ExceptionClear.
        unsafe {
            let ex = (self.functions().ExceptionOccurred)(self.env);
            (self.functions().ExceptionClear)(self.env);
            self.pending.set(false);
            Object(ex, PhantomData)
        }
    }

    /// Returns false while a throwable is pending, without reentering Java.
    pub fn same(&self, a: Object<'frame>, b: Object<'frame>) -> bool {
        if self.pending.get() {
            return false;
        }
        // SAFETY: both local references belong to this call. Null is valid.
        unsafe { (self.functions().IsSameObject)(self.env, a.0, b.0) }
    }

    /// Check a catch type in the defining adapter's class loader. A null
    /// expression is never an instance of a Java reference type.
    pub fn instance_of(&self, object: Object<'frame>, name: &CStr) -> Result<bool> {
        self.ready()?;
        if object.is_null() {
            return Ok(false);
        }
        if jni::strings::JNIStr::from_cstr(name).is_none() {
            self.exception(
                c"java/lang/IllegalArgumentException",
                c"invalid modified UTF-8 class name",
            );
            return Err(self.thrown());
        }
        let t = self.functions();
        // SAFETY: the current native method owns both local references. Do
        // not retain a class reference or continue if resolution threw.
        unsafe {
            let class = (t.FindClass)(self.env, name.as_ptr());
            if class.is_null() {
                return Err(self.thrown());
            }
            let result = (t.IsInstanceOf)(self.env, object.0, class);
            (t.DeleteLocalRef)(self.env, class);
            self.checked(result)
        }
    }

    fn expect_array(&self, object: Object<'frame>, kind: &CStr) -> Result<()> {
        if self.instance_of(object, kind)? {
            Ok(())
        } else {
            self.exception(
                c"java/lang/IllegalArgumentException",
                c"wrong JVM array type",
            );
            Err(self.thrown())
        }
    }

    /// Skip class lookup when a generator has the exact array descriptor.
    /// Null arguments still raise a Java NullPointerException.
    ///
    /// # Safety
    /// The JVM declaration must guarantee that a non-null object is a
    /// primitive array with elements of the exact JNI type `T`. For an
    /// erased Object, use the checked `read_ints`, `write_ints` etc. instead.
    #[inline]
    pub unsafe fn declared_array<T>(
        &self,
        object: Object<'frame>,
    ) -> Result<PrimitiveArray<'_, 'frame, T>> {
        self.ready()?;
        if object.is_null() {
            self.exception(c"java/lang/NullPointerException", c"null primitive array");
            return Err(self.thrown());
        }
        Ok(PrimitiveArray {
            context: self,
            object,
            element: PhantomData,
        })
    }

    fn array_size(&self, count: usize) -> Result<i32> {
        i32::try_from(count).map_err(|_| {
            self.exception(c"java/lang/IllegalArgumentException", c"array too large");
            self.thrown()
        })
    }

    /// # Safety
    /// The referenced object must be a Java Throwable or null.
    pub unsafe fn raise(&self, throwable: Object<'frame>) -> Thrown {
        if self.pending.get() {
            return self.thrown();
        }
        if throwable.is_null() {
            self.exception(c"java/lang/NullPointerException", c"throw null");
        } else {
            // SAFETY: the caller verified the throwable's type.
            unsafe { (self.functions().Throw)(self.env, throwable.0) };
        }
        self.thrown()
    }

    pub fn divide_by_zero(&self) -> Thrown {
        self.exception(c"java/lang/ArithmeticException", c"/ by zero");
        self.thrown()
    }

    fn exception(&self, class: &CStr, message: &CStr) {
        // SAFETY: all callers use bootstrap exception types with a String
        // constructor. Do not replace an earlier pending exception.
        unsafe {
            let t = self.functions();
            if !(t.ExceptionCheck)(self.env) {
                let class = (t.FindClass)(self.env, class.as_ptr());
                if !class.is_null() {
                    (t.ThrowNew)(self.env, class, message.as_ptr());
                    (t.DeleteLocalRef)(self.env, class);
                }
            }
        }
    }

    #[inline]
    fn method(&self, site: Option<&Site>, name: &CStr, desc: &CStr) -> Result<jmethodID> {
        if let Some(site) = site {
            let id = site.0.load(Ordering::Acquire);
            if !id.is_null() {
                return Ok(id);
            }
        }
        let f = self.functions();
        let lookup = if self.receiver.is_null() {
            f.GetStaticMethodID
        } else {
            f.GetMethodID
        };
        // SAFETY: the adapter supplies a live declaring class and two
        // nul-terminated constant strings. Resolution may reenter the JVM.
        let id = unsafe { lookup(self.env, self.class, name.as_ptr(), desc.as_ptr()) };
        if id.is_null() {
            return Err(self.thrown());
        }
        if let Some(site) = site {
            site.0.store(id, Ordering::Release);
        }
        Ok(id)
    }

    /// # Safety
    /// The generated adapter must match the JVM method name, signature,
    /// receiver, argument union tags and return type. If provided, a cache
    /// slot must be unique to this method and this defining class.
    #[inline]
    pub unsafe fn invoke<T: Return<'frame>>(
        &self,
        site: Option<&Site>,
        name: &CStr,
        desc: &CStr,
        args: &[jvalue],
    ) -> Result<T> {
        self.ready()?;
        let id = self.method(site, name, desc)?;
        // SAFETY: the caller provided the exact method descriptor and arguments.
        self.checked(unsafe { T::invoke(self, id, args.as_ptr()) })
    }
}

// Use region transfers instead of holding a critical (potentially pinned)
// heap reference while executing Rust or re-entering the JVM.
macro_rules! regions {
    ($ty:ty, $desc:literal, $read:ident, $write:ident, $new:ident, $get:ident, $set:ident, $create:ident) => {
        impl PrimitiveArray<'_, '_, $ty> {
            /// Copy a JVM array region into Rust-owned memory.
            #[inline]
            pub fn read(&self, offset: i32, to: &mut [$ty]) -> Result<()> {
                let ctx = self.context;
                ctx.ready()?;
                let len = ctx.array_size(to.len())?;
                // SAFETY: the private constructor guarantees the exact JNI
                // type. The destination has space for len elements.
                unsafe {
                    (ctx.functions().$get)(ctx.env, self.object.0, offset, len, to.as_mut_ptr())
                };
                ctx.checked(())
            }

            /// Copy Rust-owned memory into a JVM array region.
            #[inline]
            pub fn write(&self, offset: i32, from: &[$ty]) -> Result<()> {
                let ctx = self.context;
                ctx.ready()?;
                let len = ctx.array_size(from.len())?;
                // SAFETY: from contains len elements matching the array's JNI type.
                unsafe {
                    (ctx.functions().$set)(ctx.env, self.object.0, offset, len, from.as_ptr())
                };
                ctx.checked(())
            }
        }

        impl<'frame> Context<'frame> {
            /// Copy a region into Rust-owned memory. The JVM checks the range.
            pub fn $read(&self, array: Object<'frame>, offset: i32, to: &mut [$ty]) -> Result<()> {
                self.expect_array(array, $desc)?;
                // SAFETY: expect_array verified the exact primitive array type.
                unsafe { self.declared_array::<$ty>(array) }?.read(offset, to)
            }

            /// Copy a slice into an existing Java array. The JVM checks the range.
            pub fn $write(&self, array: Object<'frame>, offset: i32, from: &[$ty]) -> Result<()> {
                self.expect_array(array, $desc)?;
                // SAFETY: expect_array verified the exact primitive array type.
                unsafe { self.declared_array::<$ty>(array) }?.write(offset, from)
            }

            /// Allocate a Java array in this local frame and copy the slice into it.
            pub fn $new(&self, values: &[$ty]) -> Result<Object<'frame>> {
                self.ready()?;
                let length = self.array_size(values.len())?;
                let f = self.functions();
                // SAFETY: the array constructor and setter agree on the type,
                // and the input slice covers its entire allocation.
                unsafe {
                    let array = (f.$create)(self.env, length);
                    if array.is_null() {
                        return Err(self.thrown());
                    }
                    (f.$set)(self.env, array, 0, length, values.as_ptr());
                    self.checked(Object(array, PhantomData))
                }
            }
        }
    };
}

regions!(
    i8,
    c"[B",
    read_bytes,
    write_bytes,
    bytes,
    GetByteArrayRegion,
    SetByteArrayRegion,
    NewByteArray
);
regions!(
    u16,
    c"[C",
    read_chars,
    write_chars,
    chars,
    GetCharArrayRegion,
    SetCharArrayRegion,
    NewCharArray
);
regions!(
    i16,
    c"[S",
    read_shorts,
    write_shorts,
    shorts,
    GetShortArrayRegion,
    SetShortArrayRegion,
    NewShortArray
);
regions!(
    i32,
    c"[I",
    read_ints,
    write_ints,
    ints,
    GetIntArrayRegion,
    SetIntArrayRegion,
    NewIntArray
);
regions!(
    i64,
    c"[J",
    read_longs,
    write_longs,
    longs,
    GetLongArrayRegion,
    SetLongArrayRegion,
    NewLongArray
);
regions!(
    f32,
    c"[F",
    read_floats,
    write_floats,
    floats,
    GetFloatArrayRegion,
    SetFloatArrayRegion,
    NewFloatArray
);
regions!(
    f64,
    c"[D",
    read_doubles,
    write_doubles,
    doubles,
    GetDoubleArrayRegion,
    SetDoubleArrayRegion,
    NewDoubleArray
);

/// Only for generated JNI functions.
///
/// # Safety
/// All parameters must come directly from a native JVM call with a non-null
/// declaring class. The frame must be live on this thread for the duration
/// of the closure. The result must use the native method's declared ABI.
#[inline]
pub unsafe fn boundary<'frame, T: Return<'frame>>(
    env: *mut JNIEnv,
    class: jclass,
    receiver: Object<'frame>,
    f: impl FnOnce(&Context<'frame>) -> Result<T>,
) -> T {
    let context = Context {
        env,
        class,
        pending: Cell::new(false),
        receiver,
    };
    match catch_unwind(AssertUnwindSafe(|| f(&context))) {
        Ok(Ok(value)) => value,
        Ok(Err(_)) => T::default(),
        Err(payload) => {
            // An adversarial panic payload could panic again during drop.
            std::mem::forget(payload);
            context.exception(
                c"java/lang/RuntimeException",
                c"panic in Rust Fabric JVM adapter",
            );
            T::default()
        }
    }
}

/// # Safety
/// Implementations must use the JNI return ABI for this type. The default
/// value must be a valid return value and its construction must never panic.
pub unsafe trait Return<'frame>: Default + Sized {
    /// # Safety
    /// The method must belong to the context's class and accept these arguments.
    unsafe fn invoke(context: &Context<'frame>, id: jmethodID, args: *const jvalue) -> Self;
}

macro_rules! returns {
    ($t:ty, $static:ident, $instance:ident, $convert:expr) => {
        // SAFETY: these pairs use identical argument lists and return types.
        unsafe impl<'frame> Return<'frame> for $t {
            #[inline]
            unsafe fn invoke(c: &Context<'frame>, id: jmethodID, args: *const jvalue) -> Self {
                let f = c.functions();
                // SAFETY: caller supplies the method id and matching signature.
                let value = unsafe {
                    if c.receiver.is_null() {
                        (f.$static)(c.env, c.class, id, args)
                    } else {
                        (f.$instance)(c.env, c.receiver.0, c.class, id, args)
                    }
                };
                ($convert)(value)
            }
        }
    };
}
macro_rules! scalar {
    ($t:ty,$field:ident,$static:ident,$instance:ident) => {
        impl Argument for $t {
            fn value(self) -> jvalue {
                jvalue { $field: self }
            }
        }
        returns!($t, $static, $instance, std::convert::identity);
    };
}
scalar!(
    bool,
    z,
    CallStaticBooleanMethodA,
    CallNonvirtualBooleanMethodA
);
scalar!(i8, b, CallStaticByteMethodA, CallNonvirtualByteMethodA);
scalar!(i16, s, CallStaticShortMethodA, CallNonvirtualShortMethodA);
scalar!(u16, c, CallStaticCharMethodA, CallNonvirtualCharMethodA);
scalar!(i32, i, CallStaticIntMethodA, CallNonvirtualIntMethodA);
scalar!(i64, j, CallStaticLongMethodA, CallNonvirtualLongMethodA);
scalar!(f32, f, CallStaticFloatMethodA, CallNonvirtualFloatMethodA);
scalar!(f64, d, CallStaticDoubleMethodA, CallNonvirtualDoubleMethodA);
returns!(
    (),
    CallStaticVoidMethodA,
    CallNonvirtualVoidMethodA,
    std::convert::identity
);
returns!(
    Object<'frame>,
    CallStaticObjectMethodA,
    CallNonvirtualObjectMethodA,
    |raw| Object(raw, PhantomData)
);
