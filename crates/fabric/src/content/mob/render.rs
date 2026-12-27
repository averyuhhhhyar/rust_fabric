//! Static geometry baked once by Minecraft's renderer provider. Texture and
//! state choices are data, so drawing needs neither JNI nor live Rust handles.
use super::{MobType, RegistrationError};

/// A textured cuboid. Coordinates are in sixteenths of a block relative to the
/// mob's feet, with positive Y up. The UV pair is the top-left corner of a
/// vanilla unwrapped box in the supplied texture.
#[derive(Clone, Copy, Debug)]
pub struct Cuboid {
    from: [i16; 3],
    size: [u8; 3],
    uv: [u16; 2],
}

impl Cuboid {
    pub const fn new(from: [i16; 3], size: [u8; 3], uv: [u16; 2]) -> Self {
        Self { from, size, uv }
    }

    fn encode(self, atlas: [u16; 2], out: &mut Vec<u8>) -> Result<(), RegistrationError> {
        let [u, v] = self.uv.map(u32::from);
        let [w, h, d] = self.size.map(u32::from);
        let [tw, th] = atlas.map(u32::from);
        if self.size.contains(&0) || u + 2 * (w + d) > tw || v + h + d > th {
            return Err(RegistrationError::InvalidRenderer);
        }
        let [x, y, z] = self.from;
        let y = i16::try_from(24 - i32::from(y) - h as i32)
            .map_err(|_| RegistrationError::InvalidRenderer)?;
        for value in [x, y, z] {
            out.extend(value.to_be_bytes());
        }
        out.extend(self.size);
        for value in self.uv {
            out.extend(value.to_be_bytes());
        }
        Ok(())
    }
}

/// A client renderer over the synchronized mob. Textures are fully qualified
/// paths such as `amber:textures/entity/glider.png` in a resource pack.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Renderer {
    texture: &'static str,
    atlas: [u16; 2],
    cubes: &'static [Cuboid],
    shadow: f32,
    variant: Option<(u32, &'static str)>,
}

impl Renderer {
    pub const fn new(texture: &'static str, atlas: [u16; 2], cubes: &'static [Cuboid]) -> Self {
        Self {
            texture,
            atlas,
            cubes,
            shadow: 0.0,
            variant: None,
        }
    }

    /// Shadow radius in blocks.
    pub const fn shadow(mut self, radius: f32) -> Self {
        self.shadow = radius;
        self
    }

    /// Use the alternate texture whenever any masked bit of the current
    /// synchronized MobData is set. Both textures share one UV layout.
    pub const fn variant(mut self, mask: u32, texture: &'static str) -> Self {
        self.variant = Some((mask, texture));
        self
    }

    pub(super) fn encode(self, out: &mut Vec<u8>) -> Result<(), RegistrationError> {
        if self.cubes.is_empty()
            || self.cubes.len() > 255
            || !self.shadow.is_finite()
            || self.shadow < 0.0
            || matches!(self.variant, Some((0, _)))
        {
            return Err(RegistrationError::InvalidRenderer);
        }
        out.extend(self.variant.map_or(0, |(mask, _)| mask).to_be_bytes());
        for texture in std::iter::once(self.texture).chain(self.variant.map(|(_, texture)| texture))
        {
            if !texture
                .split_once(':')
                .is_some_and(|(_, path)| path.starts_with("textures/") && path.ends_with(".png"))
            {
                return Err(RegistrationError::InvalidRenderer);
            }
            super::write_key(texture, out)?;
        }
        out.extend(self.shadow.to_be_bytes());
        for value in self.atlas {
            out.extend(value.to_be_bytes());
        }
        out.push(self.cubes.len() as u8);
        for cube in self.cubes {
            cube.encode(self.atlas, out)?;
        }
        Ok(())
    }
}

impl MobType {
    /// Set the model in the common declaration. Registration runs only in
    /// this mod's ClientModInitializer. Use 1–255 cubes with UVs inside the atlas.
    pub fn renderer(mut self, renderer: Renderer) -> Self {
        if !fabric_bindings::CONTENT_MOB_RENDER {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.mob_render]__");
        }
        self.renderer = Some(renderer);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBES: &[Cuboid] = &[Cuboid::new([-4, 2, -3], [8, 5, 6], [4, 3])];
    const MODEL: Renderer = Renderer::new("demo:textures/glider.png", [32, 14], CUBES);

    #[test]
    fn validates_uvs_variant_and_shadow_before_registration() {
        let mut data = Vec::new();
        MODEL.encode(&mut data).unwrap();
        assert_eq!(&data[..4], &[0; 4]);
        // A five-pixel cube two pixels above the feet starts at Y=17.
        assert_eq!(
            &data[data.len() - 13..],
            &[255, 252, 0, 17, 255, 253, 8, 5, 6, 0, 4, 0, 3]
        );
        for invalid in [
            Renderer::new("demo:textures/glider.png", [31, 14], CUBES),
            Renderer::new("demo:textures/glider.png", [32, 13], CUBES),
            Renderer::new("demo:glider.png", [32, 14], CUBES),
            Renderer::new("demo:textures/glider.png", [32, 14], &[]),
            MODEL.shadow(-0.5),
            MODEL.shadow(f32::NAN),
            MODEL.variant(0, "demo:textures/night.png"),
            MODEL.variant(3, "broken"),
        ] {
            assert!(invalid.encode(&mut Vec::new()).is_err());
        }
    }
}
