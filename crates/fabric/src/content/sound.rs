//! Named sound events and client-local UI playback. The game resolves the
//! current pack's sound selection on each call. No Rust value owns a stream.

use super::{ItemKey, RegistrationError};
use crate::minecraft::client::Minecraft;
use jni::{JValue, errors::Error, jni_sig, jni_str, objects::Auto};

/// A validated sound event key. This names an event, never an audio file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SoundKey<'a>(ItemKey<'a>);

impl<'a> SoundKey<'a> {
    pub fn parse(name: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(name).map(Self)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Register during common initialization. Supply a fixed positive
    /// distance in blocks or `None` for Minecraft's volume-based range.
    /// Provide the event's definition in the mod's sounds.json.
    pub fn register(self, range: Option<f32>) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_SOUND {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.sound]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        self.declare(range)
    }

    fn declare(self, range: Option<f32>) -> Result<Self, RegistrationError> {
        if range.is_some_and(|n| !n.is_finite() || n <= 0.0) {
            return Err(RegistrationError::InvalidSoundRange);
        }
        super::tables::sound(self.as_str(), range.unwrap_or_default().to_be_bytes())?;
        Ok(self)
    }

    /// Play once on the client UI channel, relative to the listener.
    /// The event can belong to the game, this mod, or another loaded mod.
    pub fn play_ui(
        self,
        client: &Minecraft<'_, '_>,
        options: Playback<'_>,
    ) -> crate::Result<PlayResult> {
        if !fabric_bindings::CLIENT_SOUND {
            return fabric_bindings::omitted("__rustfabric_use_v2[client.sound.play.v1]__");
        }
        client.with_java(|java, raw| {
            let key = Auto::new(java.env.new_string(self.as_str())?);
            let source = Auto::new(
                java.env
                    .new_string(options.source.map_or("", SoundKey::as_str))?,
            );
            let result = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("playSound"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;FF)I"),
                    &[
                        JValue::Object(raw.as_ref()),
                        JValue::Object(&key),
                        JValue::Object(&source),
                        JValue::Float(options.volume),
                        JValue::Float(options.pitch),
                    ],
                )?
                .i()?;
            match result {
                0 => Ok(PlayResult::Unavailable),
                1 => Ok(PlayResult::NotStarted),
                2 => Ok(PlayResult::Started),
                3 => Ok(PlayResult::StartedSilently),
                _ => Err(Error::WrongObjectType),
            }
        })
    }
}

/// UI volume and pitch with an optional pack-resolved stream source.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Playback<'a> {
    volume: f32,
    pitch: f32,
    source: Option<SoundKey<'a>>,
}

impl Default for Playback<'_> {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pitch: 1.0,
            source: None,
        }
    }
}

impl<'a> Playback<'a> {
    /// Accept finite volume in 0..=1 and pitch in 0.5..=2.
    pub fn new(volume: f32, pitch: f32) -> Option<Self> {
        ((0.0..=1.0).contains(&volume) && (0.5..=2.0).contains(&pitch)).then_some(Self {
            volume,
            pitch,
            source: None,
        })
    }

    /// Replace Fabric's streamed empty placeholder with the selected resource
    /// from another registered sound event. Only resources from the current
    /// game packs are eligible. The source cannot itself be a placeholder.
    pub const fn stream_from(mut self, source: SoundKey<'a>) -> Self {
        self.source = Some(source);
        self
    }
}

/// Result of submitting one playback request on the owning client thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayResult {
    /// An event, selected pack resource or required streamed placeholder was missing.
    Unavailable,
    /// The sound engine declined playback, for example due to zero volume.
    NotStarted,
    Started,
    StartedSilently,
}

#[cfg(test)]
mod tests {
    use super::super::tables;
    use super::*;
    #[test]
    fn ui_input_is_bounded() {
        assert!(Playback::new(0.0, 0.5).is_some() && Playback::new(1.0, 2.0).is_some());
        for value in [-1.0, f32::INFINITY, f32::NAN, 3.0] {
            assert!(Playback::new(value, 1.0).is_none());
            assert!(Playback::new(1.0, value).is_none());
        }
        assert!(Playback::new(1.0, 0.0).is_none());
        for id in [
            "bad",
            "file:///tmp/a",
            "r:../x",
            "r:/a",
            "https://example.test",
        ] {
            assert_eq!(SoundKey::parse(id), Err(RegistrationError::InvalidKey));
        }
    }

    #[test]
    fn declaration_is_atomic_and_scoped() {
        let a = SoundKey::parse("m:a").unwrap();
        assert_eq!(a.declare(None), Err(RegistrationError::OutsideInitializer));
        assert_eq!(
            tables::initialize("m", || {
                for value in [-1.0, 0.0, -0.0, f32::INFINITY, f32::NAN] {
                    assert_eq!(
                        a.declare(Some(value)),
                        Err(RegistrationError::InvalidSoundRange)
                    );
                }
                assert_eq!(
                    SoundKey::parse("minecraft:a").unwrap().declare(None),
                    Err(RegistrationError::ForeignNamespace)
                );
                assert_eq!(a.declare(Some(8.0)), Ok(a));
                assert_eq!(a.declare(None), Err(RegistrationError::Duplicate));
                SoundKey::parse("m:b").unwrap().declare(None).unwrap();
                0
            }),
            0
        );
        let mut bytes = [0; 24];
        assert_eq!(tables::take(&mut bytes), 24);
        assert_eq!(&bytes, b"RFC2\0\x03m:a\x0c\x41\0\0\0\0\x03m:b\x0c\0\0\0\0");
    }
}
