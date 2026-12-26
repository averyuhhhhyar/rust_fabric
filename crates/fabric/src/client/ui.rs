//! Rust-authored options and startup screens. The generated adapter owns
//! widgets and configuration files. Only installation, changed settings and
//! active progress checks cross the Panama boundary.
use std::{
    io::{Cursor, Write},
    sync::OnceLock,
    time::Duration,
};

/// Rendering and world data the adapter should keep active after a change.
/// The generated bridge checks these gates before collecting any frame data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    pub world: bool,
    pub post: bool,
    pub sections: bool,
}

impl Activity {
    pub const ALL: Self = Self {
        world: true,
        post: true,
        sections: true,
    };
    pub const OFF: Self = Self {
        world: false,
        post: false,
        sections: false,
    };

    fn flags(self) -> i32 {
        i32::from(self.world) | (i32::from(self.post) << 1) | (i32::from(self.sections) << 2)
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Toggle,
    Slider(i32, i32),
    Choice(&'static [(i32, &'static str)]),
}

/// Settings use stable file keys and independent, human-readable labels.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    kind: Kind,
    initial: i32,
}

impl Control {
    pub const fn toggle(key: &'static str, label: &'static str, initial: bool) -> Self {
        Self {
            key,
            label,
            hint: "",
            kind: Kind::Toggle,
            initial: initial as i32,
        }
    }

    pub const fn slider(
        key: &'static str,
        label: &'static str,
        low: i32,
        high: i32,
        initial: i32,
    ) -> Self {
        Self {
            key,
            label,
            hint: "",
            kind: Kind::Slider(low, high),
            initial,
        }
    }

    pub const fn choice(
        key: &'static str,
        label: &'static str,
        choices: &'static [(i32, &'static str)],
        initial: i32,
    ) -> Self {
        Self {
            key,
            label,
            hint: "",
            kind: Kind::Choice(choices),
            initial,
        }
    }

    pub const fn hint(self, hint: &'static str) -> Self {
        Self { hint, ..self }
    }

    fn accepts(&self, value: i32) -> bool {
        match self.kind {
            Kind::Toggle => matches!(value, 0 | 1),
            Kind::Slider(lo, hi) => lo < hi && (lo..=hi).contains(&value),
            Kind::Choice(items) => items.iter().any(|&(n, _)| n == value),
        }
    }

    fn encode(&self, out: &mut Descriptor<'_>) {
        for field in [self.key, self.label, self.hint] {
            out.text(field);
        }
        out.word(self.initial);
        match self.kind {
            Kind::Toggle => out.word(0),
            Kind::Slider(low, high) => {
                out.word(1);
                out.word(low);
                out.word(high);
            }
            Kind::Choice(items) => {
                out.word(2);
                out.word(items.len() as i32);
                for &(value, label) in items {
                    out.word(value);
                    out.text(label);
                }
            }
        }
    }
}

/// A complete, validated settings change on the Minecraft client thread.
pub struct Values<'a> {
    controls: &'a [Control],
    values: &'a [i32],
}

impl Values<'_> {
    /// Read a slider or choice by its stable key. An unknown key is a mod error.
    pub fn number(&self, key: &str) -> i32 {
        self.controls
            .iter()
            .position(|c| c.key == key)
            .map(|index| self.values[index])
            .unwrap_or_else(|| panic!("unknown client setting {key}"))
    }

    pub fn enabled(&self, key: &str) -> bool {
        self.number(key) != 0
    }
}

/// A page linked from Minecraft's Options screen. The callback runs once
/// with persisted values during startup, then when the user applies changes.
pub struct Page {
    pub button: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub hint: &'static str,
    pub controls: &'static [Control],
}

type OnChange = fn(&Values<'_>) -> Activity;
static OPTIONS: OnceLock<(Page, OnChange)> = OnceLock::new();

impl Page {
    /// Install once during client initialization. Duplicate keys, invalid
    /// defaults and malformed ranges are reported immediately.
    pub fn install(self, changed: OnChange) {
        if !fabric_bindings::CLIENT_OPTIONS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.options]__");
        }
        self.validate();
        assert!(
            OPTIONS.set((self, changed)).is_ok(),
            "client options already installed"
        );
    }

    fn validate(&self) {
        assert!(!self.controls.is_empty(), "empty options page");
        for (i, c) in self.controls.iter().enumerate() {
            assert!(
                !c.key.is_empty()
                    && !c.key.starts_with("fabric.")
                    && c.key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
                "invalid or reserved option key {}",
                c.key
            );
            assert!(
                self.controls[..i].iter().all(|prev| prev.key != c.key),
                "duplicate option key {}",
                c.key
            );
            assert!(c.accepts(c.initial), "invalid default for {}", c.key);
            if let Kind::Choice(items) = c.kind {
                for (j, (value, _)) in items.iter().enumerate() {
                    assert!(
                        items[..j].iter().all(|p| p.0 != *value),
                        "duplicate choice for {}",
                        c.key
                    );
                }
            }
        }
    }
}

/// Graphics backend reported at startup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    Vulkan,
    Other,
}

/// Progress and error indices are zero-based. Elapsed time is work completed
/// so far and is used for estimates when the driver has no saved timings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Waiting,
    Working(usize, Duration),
    Ready(Duration),
    Failed(usize),
}

pub struct Startup {
    pub title: &'static str,
    pub waiting: &'static str,
    pub stages: &'static [&'static str],
    pub finished: &'static str,
    pub unavailable: &'static str,
    pub errors: &'static [&'static str],
    pub continue_hint: &'static str,
}

type Poll = fn(Renderer) -> Progress;
static STARTUP: OnceLock<(Startup, Poll)> = OnceLock::new();

impl Startup {
    /// Present progress at the title screen, or in a directly joined world.
    /// The callback must return promptly. Long work belongs on a worker.
    pub fn install(self, poll: Poll) {
        if !fabric_bindings::CLIENT_STARTUP {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.startup]__");
        }
        assert!(
            !self.stages.is_empty() && !self.errors.is_empty(),
            "missing startup steps or errors"
        );
        assert!(
            STARTUP.set((self, poll)).is_ok(),
            "startup already installed"
        );
    }

    fn encode(&self, progress: Progress) -> i64 {
        let (code, time) = match progress {
            Progress::Waiting => (0, Duration::ZERO),
            Progress::Working(i, time) if i < self.stages.len() => (1 + i as i64, time),
            Progress::Ready(time) => (1 + self.stages.len() as i64, time),
            Progress::Failed(i) if i < self.errors.len() => (-1 - i as i64, Duration::ZERO),
            _ => panic!("invalid startup progress index"),
        };
        (code << 32) | time.as_millis().min(u128::from(u32::MAX)) as i64
    }
}

// Installation only. Java reads big-endian words and standard UTF-8, never
// modified UTF-8. The adapter reserves 64 KiB and reads only the filled prefix.
struct Descriptor<'a>(Cursor<&'a mut [u8]>);
impl Descriptor<'_> {
    fn bytes(&mut self, data: &[u8]) {
        self.0
            .write_all(data)
            .expect("client screen description exceeds 64 KiB");
    }
    fn word(&mut self, value: i32) {
        self.bytes(&value.to_be_bytes());
    }
    fn text(&mut self, value: &str) {
        self.word(value.len() as i32);
        self.bytes(value.as_bytes());
    }
}

#[doc(hidden)]
pub fn options(out: &mut [u8]) -> i32 {
    let Some((page, _)) = OPTIONS.get() else {
        return 0;
    };
    let mut out = Descriptor(Cursor::new(out));
    for value in [page.button, page.title, page.subtitle, page.hint] {
        out.text(value);
    }
    out.word(page.controls.len() as i32);
    for control in page.controls {
        control.encode(&mut out);
    }
    out.0.position() as i32
}

#[doc(hidden)]
pub fn apply(values: &[i32]) -> i32 {
    let Some((page, changed)) = OPTIONS.get() else {
        return Activity::ALL.flags();
    };
    assert!(
        values.len() == page.controls.len()
            && page.controls.iter().zip(values).all(|(c, &v)| c.accepts(v)),
        "invalid client settings payload"
    );
    changed(&Values {
        controls: page.controls,
        values,
    })
    .flags()
}

#[doc(hidden)]
pub fn startup(out: &mut [u8]) -> i32 {
    let Some((ui, _)) = STARTUP.get() else {
        return 0;
    };
    let mut out = Descriptor(Cursor::new(out));
    for value in [
        ui.title,
        ui.waiting,
        ui.finished,
        ui.unavailable,
        ui.continue_hint,
    ] {
        out.text(value);
    }
    for labels in [ui.stages, ui.errors] {
        out.word(labels.len() as i32);
        for label in labels {
            out.text(label);
        }
    }
    out.0.position() as i32
}

#[doc(hidden)]
pub fn progress(vulkan: bool) -> i64 {
    let (ui, poll) = STARTUP.get().expect("startup descriptor required");
    ui.encode(poll(if vulkan {
        Renderer::Vulkan
    } else {
        Renderer::Other
    }))
}
