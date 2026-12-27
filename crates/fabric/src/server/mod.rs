//! Server-thread APIs for dedicated and integrated servers.
//!
//! Register commands from a mod initializer. Only owned snapshots may leave
//! the callback. The context and its live Java objects stay on the server.
//!
//! ```compile_fail
//! use fabric::server::commands::Context;
//! fn cannot_share(context: &mut Context<'_, '_>) {
//!     std::thread::scope(|s| {
//!         s.spawn(move || context.position());
//!     });
//! }
//! ```
pub mod biomes;
pub mod blocks;
pub mod brigadier;
pub mod chat;
pub mod commands;
mod held;
pub mod play;
pub mod player;
mod transfers;
