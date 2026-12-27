// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
pub(crate) mod asset;
pub(crate) mod collection;
pub(crate) mod direction;
pub mod eventbus;
pub mod io {
    pub mod file {
        pub mod more_paths;
        pub(crate) mod schematics;
    }
}
pub mod location;
pub(crate) mod numbers;
pub mod side_effect_set;
pub mod string;
mod task;
