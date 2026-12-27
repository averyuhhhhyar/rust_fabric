// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! An independent translation of EngineHub WorldEdit's Fabric command path.
//! All commands share one Brigadier adapter. Geometry and session logic live
//! in Rust, while reads and writes use game-thread batches.
pub mod command;
mod compat;
mod edit_session;
mod extent;
pub mod function;
mod history;
pub mod internal;
pub mod local_session;
pub mod math;
mod platform {
    pub(crate) mod permissions;
}
pub mod regions;
mod settings;
pub mod util;
pub mod world {
    pub(crate) mod chunk;
    pub mod registry;
    pub mod snapshot {
        pub mod experimental {
            pub mod fs;
            pub(crate) mod restore;
        }
    }
}

use fabric::{ModInitializer, event::ServerLifecycleEvents};

#[fabric::init(
    id = "worldedit",
    group = "dev.rustfabric.examples",
    name = "WorldEdit (Rust Fabric)"
)]
pub struct WorldEdit;

impl ModInitializer for WorldEdit {
    fn on_initialize() {
        command::install();
        internal::command::activate();
        compat::lifecycle::install();
        ServerLifecycleEvents::SERVER_STOPPED.register_local(|_| {
            local_session::clear();
            settings::clear();
            Ok(())
        });
    }
}

#[derive(Debug)]
enum Error {
    Game(fabric::FabricError),
    User(String),
    Usage(String),
    ChangeLimit(i32),
    BrushRadius(i32),
    NumberExpected(String),
    Diagnostic(&'static str, String, &'static std::panic::Location<'static>),
    DuplicateFlag(char),
    InvalidSubcommand(String),
    InvalidFilename(String),
    Missing(&'static str),
    Invalid {
        arg: String,
        reason: String,
        expected: Expected,
    },
}

#[derive(Debug)]
enum Expected {
    CommaSeparated(&'static str),
    Text(String),
    Choices(&'static [&'static str]),
    Alternatives(&'static [&'static str]),
}

type Result<T> = std::result::Result<T, Error>;

impl Error {
    #[track_caller]
    fn diagnostic(kind: &'static str, detail: String) -> Self {
        Self::Diagnostic(kind, detail, std::panic::Location::caller())
    }

    fn message(text: impl Into<String>) -> Self {
        Self::User(text.into())
    }
    fn usage(text: impl Into<String>) -> Self {
        Self::Usage(text.into())
    }
    fn bad_value(arg: &str, reason: impl Into<String>, expected: &str) -> Self {
        Self::invalid(arg, reason, Expected::Text(expected.to_owned()))
    }

    fn invalid(arg: &str, reason: impl Into<String>, expected: Expected) -> Self {
        Self::Invalid {
            arg: arg.to_owned(),
            reason: reason.into(),
            expected,
        }
    }
}

impl From<fabric::FabricError> for Error {
    fn from(value: fabric::FabricError) -> Self {
        Self::Game(value)
    }
}
