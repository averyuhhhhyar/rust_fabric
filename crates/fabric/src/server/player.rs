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
    /// Read the same lazy item key table as MinecraftServer::items.
    /// Validate a configured item before giving it to a player. An inventory
    /// can accept zero items even when the registered item is valid.
    pub fn items(&mut self) -> Result<&'static fabric_bindings::Registry<fabric_bindings::ItemId>> {
        fabric_bindings::command_items(self.env, self.bridge)
    }

    /// Login name of the player executing this command, if any.
    pub fn player_name(&mut self) -> Result<Option<String>> {
        if !fabric_bindings::SERVER_PLAYER_NAME {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.player_name]__");
        }
        let value = self
            .env
            .call_method(
                self.raw,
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
                self.raw,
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
                self.raw,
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

    /// The base name of the held item in the server locale. This uses
    /// Minecraft's item-name component, ignoring any anvil display name.
    pub fn held_name(&mut self, hand: Hand) -> Result<Option<String>> {
        if !fabric_bindings::SERVER_HELD_NAME {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.held_name]__");
        }
        let value = self
            .env
            .call_method(
                self.raw,
                jni_str!("heldName"),
                jni_sig!("(Z)Ljava/lang/String;"),
                &[JValue::Bool(hand == Hand::Off)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        self.string(value).map(Some)
    }

    /// Default name in the server locale. A malformed or unknown key
    /// returns None. Recompute after resource changes instead of caching text.
    pub fn item_name(&mut self, key: &str) -> Result<Option<String>> {
        if !fabric_bindings::SERVER_ITEM_NAME {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.item_name]__");
        }
        let key = Auto::new(self.env.new_string(key)?);
        let value = self
            .env
            .call_method(
                self.raw,
                jni_str!("itemName"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        self.string(value).map(Some)
    }

    /// Request a change in the executing player's current flight state.
    /// Never grants the ability to fly. Returns false for commands without
    /// a player or when flight is not allowed.
    pub fn set_flying(&mut self, enabled: bool) -> Result<bool> {
        if !fabric_bindings::SERVER_FLIGHT {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.flight]__");
        }
        self.env
            .call_method(
                self.raw,
                jni_str!("setFlying"),
                jni_sig!("(Z)Z"),
                &[JValue::Bool(enabled)],
            )?
            .z()
    }

    /// Game time in the executing dimension, measured in ticks.
    pub fn game_time(&mut self) -> Result<i64> {
        if !fabric_bindings::SERVER_GAME_TIME {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.game_time]__");
        }
        self.env
            .call_method(self.raw, jni_str!("gameTime"), jni_sig!("()J"), &[])?
            .j()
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
                self.raw,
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
                self.raw,
                jni_str!("configDir"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        self.string(value).map(PathBuf::from)
    }
}
