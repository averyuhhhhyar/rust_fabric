//! Monomorphization turns a registration into a literal selection key. Only
//! register() refers to the marker, so constructing an unused builder or an
//! intermediate predicate cannot retain an adapter in a discovery library.
use std::marker::PhantomData;

const PREFIX: &str = "__rustfabric_use_v2[";
const SUFFIX: &str = "]__";
const MAX: usize = PREFIX.len() + 239 + SUFFIX.len();

/// The encoder runs in const evaluation. Its scratch space, duplicate checks
/// and postfix tokens are never consulted while delivering an event.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct Code {
    bytes: [u8; MAX],
    len: usize,
    seen: u16,
    period: u32,
}

impl Code {
    const EMPTY: Self = Self {
        bytes: [0; MAX],
        len: 0,
        seen: 0,
        period: 0,
    };

    const fn byte(mut self, b: u8) -> Self {
        assert!(
            self.len < MAX,
            "event filter exceeds the 239-byte metadata limit, move some conditions to when_rust()"
        );
        self.bytes[self.len] = b;
        self.len += 1;
        self
    }

    const fn text(mut self, text: &str) -> Self {
        let mut i = 0;
        let bytes = text.as_bytes();
        while i < bytes.len() {
            self = self.byte(bytes[i]);
            i += 1;
        }
        self
    }

    pub(super) const fn decimal(self, value: u32) -> Self {
        let prefix = if value >= 10 {
            self.decimal(value / 10)
        } else {
            self
        };
        prefix.byte(b'0' + (value % 10) as u8)
    }

    pub(super) const fn token(self, token: &str) -> Self {
        if self.len == 0 {
            self.text(token)
        } else {
            self.byte(b'.').text(token)
        }
    }

    pub(super) const fn word(word: &str) -> Self {
        Self::EMPTY.text(word)
    }

    const fn java_path(mut self, text: &str, class: bool) -> Self {
        let mut i = 0;
        let mut start = true;
        let mut qualified = false;
        let bytes = text.as_bytes();
        while i < bytes.len() {
            let b = bytes[i];
            if class && !start && b == b'.' {
                self = self.byte(b'/');
                start = true;
                qualified = true;
            } else {
                assert!(
                    b.is_ascii_alphabetic()
                        || b == b'_'
                        || b == b'$'
                        || (!start && b.is_ascii_digit()),
                    "expected a Java identifier"
                );
                self = self.byte(b);
                start = false;
            }
            i += 1;
        }
        assert!(
            !start && (!class || qualified),
            "expected a qualified class and a method name"
        );
        self
    }

    pub(super) const fn screen(name: &str) -> Self {
        assert!(
            !name.is_empty(),
            "screen is missing from the Fabric projection"
        );
        Self::word("screen_").text(name)
    }

    pub(super) const fn concat(self, next: Self) -> Self {
        self.token(next.as_str())
    }

    const fn once(mut self, bit: u16, word: &str) -> Self {
        assert!(
            self.seen & bit == 0,
            "duplicate or incompatible event filter"
        );
        self.seen |= bit;
        self.token(word)
    }

    const fn as_str(&self) -> &str {
        match std::str::from_utf8(self.bytes.split_at(self.len).0) {
            Ok(value) => value,
            Err(_) => panic!("invalid event filter encoding"),
        }
    }
}

/// A type describes the operations. The registration object stores no
/// expression nodes, function pointers or runtime interpretation state.
#[doc(hidden)]
pub trait Program {
    const CODE: Code;
}

impl Program for () {
    const CODE: Code = Code::EMPTY;
}

#[doc(hidden)]
pub struct Step<P, Op>(PhantomData<fn() -> (P, Op)>);

pub struct When<E>(PhantomData<E>);
impl<P: Program, E: Program> Program for Step<P, When<E>> {
    const CODE: Code = P::CODE.concat(E::CODE).token("when");
}

#[cfg(any(feature = "parallel", feature = "async"))]
pub struct IsReady;
#[cfg(any(feature = "parallel", feature = "async"))]
impl Program for Step<(), IsReady> {
    const CODE: Code = Code::word("ready");
}

pub struct Capture<S, const ADMISSION: bool, const D: bool>(PhantomData<S>);
impl<P: Program, S: super::snapshot::Snapshot, const ADMISSION: bool, const D: bool> Program
    for Step<P, Capture<S, ADMISSION, D>>
{
    const CODE: Code = P::CODE
        .token(match (D, ADMISSION) {
            (false, false) => "snapshot_",
            (false, true) => "pending_",
            (true, false) => "session_snapshot_",
            (true, true) => "session_pending_",
        })
        .decimal(S::FIELDS as u32);
}

pub struct ServerGuard<T>(PhantomData<fn() -> T>);
impl<P: Program, T: super::filter::ServerTickPredicate> Program for Step<P, ServerGuard<T>> {
    const CODE: Code = P::CODE
        .once(256, "guard_")
        .java_path(T::CLASS, true)
        .byte(b'#')
        .java_path(T::METHOD, false);
}

pub struct RequirePlayer;
pub struct RequireWorld;
impl<P: Program> Program for Step<P, RequirePlayer> {
    const CODE: Code = P::CODE.token("player");
}
impl<P: Program> Program for Step<P, RequireWorld> {
    const CODE: Code = P::CODE.token("world");
}

pub struct Every<const N: u32>;
impl<P: Program, const N: u32> Program for Step<P, Every<N>> {
    const CODE: Code = {
        assert!(N > 0, "every requires a nonzero tick period");
        let mut value = P::CODE.once(1, "every_").decimal(N);
        value.period = N;
        value
    };
}

pub struct Offset<const N: u32>;
impl<P: Program, const N: u32> Program for Step<P, Offset<N>> {
    const CODE: Code = {
        assert!(
            N < P::CODE.period,
            "offset must follow every and be smaller than its period"
        );
        P::CODE.once(2, "offset_").decimal(N)
    };
}

macro_rules! count {
    ($name:ident, $word:literal, $bit:literal) => {
        pub struct $name<const N: u32>;
        impl<P: Program, const N: u32> Program for Step<P, $name<N>> {
            const CODE: Code = {
                assert!(N > 0, concat!($word, " requires a nonzero count"));
                P::CODE.once($bit, concat!($word, "_")).decimal(N)
            };
        }
    };
}

count!(Skip, "skip", 4);
count!(Take, "take", 8);
count!(Cooldown, "cooldown", 16);
count!(Debounce, "debounce", 32);

macro_rules! exclusive {
    ($name:ident, $word:literal, $bit:literal) => {
        pub struct $name;
        impl<P: Program> Program for Step<P, $name> {
            const CODE: Code = P::CODE.once($bit, $word);
        }
    };
}

exclusive!(Enter, "enter", 64);
exclusive!(Exit, "exit", 64);
exclusive!(Change, "change", 64);
exclusive!(Slot, "slot", 128);
exclusive!(Position, "position", 128);
exclusive!(Chunk, "chunk", 128);
exclusive!(Health, "health", 128);
exclusive!(Coordinates, "coordinates", 128);
exclusive!(Velocity, "velocity", 128);

pub(super) struct Registration<const ID: i32, P>(PhantomData<P>);
impl<const ID: i32, P: Program> Registration<ID, P> {
    const KEY: Code = Code::word("filter.").decimal(ID as u32).concat(P::CODE);
    const MARKER: Code = Code::word(PREFIX).text(Self::KEY.as_str()).text(SUFFIX);
    pub(super) const GROUP: i32 = {
        let groups = fabric_bindings::FILTERS;
        let mut index = 0;
        let mut group = 0;
        while index < groups.len() {
            let (event, key) = groups[index];
            if event == ID {
                group += 1;
                if Self::KEY.equals(key) {
                    break;
                }
            }
            index += 1;
        }
        if index == groups.len() { -1 } else { group }
    };
    pub(super) const LABEL: &'static str = if Self::GROUP < 0 {
        Self::MARKER.as_str()
    } else {
        ""
    };
}

impl Code {
    const fn equals(&self, other: &str) -> bool {
        let bytes = other.as_bytes();
        if bytes.len() != self.len {
            return false;
        }
        let mut i = 0;
        while i < bytes.len() {
            if self.bytes[i] != bytes[i] {
                return false;
            }
            i += 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postfix_markers_include_the_actual_tick_and_inline_const_arguments() {
        type First = Step<Step<Step<(), RequirePlayer>, Every<20>>, Offset<3>>;
        type Tail = Step<Step<Step<First, Enter>, Take<1>>, Skip<4294967295>>;
        assert_eq!(
            Registration::<38, Tail>::MARKER.as_str(),
            "__rustfabric_use_v2[filter.38.player.every_20.offset_3.enter.take_1.skip_4294967295]__"
        );
    }
}
