//! Server-thread actor queries and inventory changes. Methods return owned
//! identifiers so no player references survive the command.
use super::commands::Context;
use crate::Result;
use jni::{JValue, jni_sig, jni_str, objects::Auto};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Main,
    Off,
}

impl Context<'_, '_> {
    /// Login name of the player executing this command, if any.
    pub fn player_name(&mut self) -> Result<Option<String>> {
        if !fabric_bindings::SERVER_PLAYER_NAME {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.player_name]__");
        }
        let value = self
            .env
            .call_method(
                &self.raw,
                jni_str!("playerName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        self.string(value).map(Some)
    }

    /// Resolve an online login name to its UUID within this server.
    pub fn online_player_id(&mut self, name: &str) -> Result<Option<String>> {
        if !fabric_bindings::SERVER_ONLINE_PLAYER {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.online_player]__");
        }
        let name = Auto::new(self.env.new_string(name)?);
        let value = self
            .env
            .call_method(
                &self.raw,
                jni_str!("onlinePlayerId"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        self.string(value).map(Some)
    }

    /// Item identifier such as `minecraft:compass`. An empty hand or a
    /// non-player command source returns None. Each call reads live state.
    pub fn held_item(&mut self, hand: Hand) -> Result<Option<String>> {
        if !fabric_bindings::SERVER_HELD_ITEM {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.held_item]__");
        }
        let value = self
            .env
            .call_method(
                &self.raw,
                jni_str!("heldItem"),
                jni_sig!("(Z)Ljava/lang/String;"),
                &[JValue::Bool(hand == Hand::Off)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        self.string(value).map(Some)
    }

    /// Offer one default stack to the executing player's inventory using
    /// Minecraft's normal insertion rules. Return the number consumed by the
    /// inventory, including creative-mode discards. Unknown items, oversized
    /// stacks and non-player sources consume nothing. Never drops leftovers.
    pub fn give_item(&mut self, key: &str, count: u8) -> Result<u8> {
        if !fabric_bindings::SERVER_GIVE_ITEM {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.give_item]__");
        }
        let key = Auto::new(self.env.new_string(key)?);
        let accepted = self
            .env
            .call_method(
                &self.raw,
                jni_str!("giveItem"),
                jni_sig!("(Ljava/lang/String;I)I"),
                &[JValue::Object(&key), JValue::Int(i32::from(count))],
            )?
            .i()?;
        u8::try_from(accepted).map_err(|_| super::commands::invalid())
    }

    /// The Fabric Loader configuration directory. Use a mod-specific
    /// subdirectory for private files, independent of the working directory.
    pub fn config_dir(&mut self) -> Result<PathBuf> {
        if !fabric_bindings::SERVER_CONFIG_DIR {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.config_dir]__");
        }
        let value = self
            .env
            .call_method(
                &self.raw,
                jni_str!("configDir"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        self.string(value).map(PathBuf::from)
    }
}
