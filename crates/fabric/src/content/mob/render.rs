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

/// An extra textured cutout layer using the renderer's atlas dimensions.
/// Each layer can have separate geometry. Movement follows the base model.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct ModelLayer {
    texture: &'static str,
    cubes: &'static [Cuboid],
    mask: u32,
}

impl ModelLayer {
    /// Draw this layer whenever the mob is visible.
    pub const fn new(texture: &'static str, cubes: &'static [Cuboid]) -> Self {
        Self {
            texture,
            cubes,
            mask: 0,
        }
    }

    /// Draw when any bit of this mask is set in synchronized MobData.
    /// Zero disables the condition.
    pub const fn when_bits(mut self, mask: u32) -> Self {
        self.mask = mask;
        self
    }
}

fn texture(path: &str, out: &mut Vec<u8>) -> Result<(), RegistrationError> {
    if !path
        .split_once(':')
        .is_some_and(|(_, path)| path.starts_with("textures/") && path.ends_with(".png"))
    {
        return Err(RegistrationError::InvalidRenderer);
    }
    super::write_key(path, out)
}

fn geometry(cubes: &[Cuboid], atlas: [u16; 2], out: &mut Vec<u8>) -> Result<(), RegistrationError> {
    if cubes.is_empty() || cubes.len() > 255 {
        return Err(RegistrationError::InvalidRenderer);
    }
    out.push(cubes.len() as u8);
    for cube in cubes {
        cube.encode(atlas, out)?;
    }
    Ok(())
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
    bob: (u8, u16),
    sway: u8,
    layers: &'static [ModelLayer],
}

impl Renderer {
    pub const fn new(texture: &'static str, atlas: [u16; 2], cubes: &'static [Cuboid]) -> Self {
        Self {
            texture,
            atlas,
            cubes,
            shadow: 0.0,
            variant: None,
            bob: (0, 0),
            sway: 0,
            layers: &[],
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

    /// Add one or more independently textured geometry layers in drawing order.
    pub fn layers(mut self, layers: &'static [ModelLayer]) -> Self {
        if !fabric_bindings::CONTENT_MOB_LAYERS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.mob_layers]__");
        }
        self.layers = layers;
        self
    }

    /// Rise from the resting pose to a peak in sixteenths of a block and back.
    /// Both height and cycle duration must be positive, or both zero to disable.
    pub fn bob(mut self, height: u8, period_ticks: u16) -> Self {
        animation();
        self.bob = (height, period_ticks);
        self
    }

    /// Roll around the feet with the walking cycle. Maximum angle in degrees, 0–180.
    pub fn walk_sway(mut self, degrees: u8) -> Self {
        animation();
        self.sway = degrees;
        self
    }

    pub(super) fn encode(self, out: &mut Vec<u8>) -> Result<(), RegistrationError> {
        let (height, period) = self.bob;
        if !self.shadow.is_finite()
            || self.shadow < 0.0
            || matches!(self.variant, Some((0, _)))
            || (height == 0) != (period == 0)
            || self.sway > 180
            || self.layers.len() > 255
        {
            return Err(RegistrationError::InvalidRenderer);
        }
        out.extend(self.variant.map_or(0, |(mask, _)| mask).to_be_bytes());
        texture(self.texture, out)?;
        if let Some((_, path)) = self.variant {
            texture(path, out)?;
        }
        out.extend(self.shadow.to_be_bytes());
        for value in self.atlas {
            out.extend(value.to_be_bytes());
        }
        geometry(self.cubes, self.atlas, out)?;
        if fabric_bindings::CONTENT_MOB_ANIMATION {
            out.push(height);
            out.extend(period.to_be_bytes());
            out.push(self.sway);
        }
        if fabric_bindings::CONTENT_MOB_LAYERS {
            out.push(self.layers.len() as u8);
            for layer in self.layers {
                out.extend(layer.mask.to_be_bytes());
                texture(layer.texture, out)?;
                geometry(layer.cubes, self.atlas, out)?;
            }
        }
        Ok(())
    }
}

fn animation() {
    if !fabric_bindings::CONTENT_MOB_ANIMATION {
        let _: crate::Result<()> =
            fabric_bindings::omitted("__rustfabric_use_v2[content.mob_animation]__");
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
        let end = data.len()
            - 4 * usize::from(fabric_bindings::CONTENT_MOB_ANIMATION)
            - usize::from(fabric_bindings::CONTENT_MOB_LAYERS);
        assert_eq!(
            &data[end - 13..end],
            &[255, 252, 0, 17, 255, 253, 8, 5, 6, 0, 4, 0, 3]
        );
        for invalid in [
            Renderer::new("demo:textures/glider.png", [31, 14], CUBES),
            Renderer::new("demo:textures/glider.png", [32, 13], CUBES),
            Renderer::new("demo:glider.png", [32, 14], CUBES),
            Renderer::new("demo:textures/glider.png", [32, 14], &[]),
            MODEL.bob(1, 0),
            MODEL.bob(0, 5),
            MODEL.walk_sway(181),
            MODEL.shadow(-0.5),
            MODEL.shadow(f32::NAN),
            MODEL.variant(0, "demo:textures/night.png"),
            MODEL.variant(3, "broken"),
        ] {
            assert!(invalid.encode(&mut Vec::new()).is_err());
        }
    }

    #[test]
    fn selected_animation_and_layers_use_the_shared_atlas() {
        const LAYER: ModelLayer =
            ModelLayer::new("demo:textures/hat.png", CUBES).when_bits(0x80000000);
        let mut data = Vec::new();
        MODEL
            .bob(5, 300)
            .walk_sway(30)
            .layers(&[LAYER])
            .encode(&mut data)
            .unwrap();
        let start = 4 + 2 + MODEL.texture.len() + 8 + 1 + 13;
        let mut expected = Vec::new();
        if fabric_bindings::CONTENT_MOB_ANIMATION {
            expected.extend([5, 1, 44, 30]);
        }
        if fabric_bindings::CONTENT_MOB_LAYERS {
            expected.extend([1, 128, 0, 0, 0, 0, LAYER.texture.len() as u8]);
            expected.extend(LAYER.texture.as_bytes());
            expected.extend(&data[start - 14..start]);
            const INVALID: &[&[ModelLayer]] = &[
                &[ModelLayer::new("broken", CUBES)],
                &[ModelLayer::new("demo:textures/hat.png", &[])],
                &[ModelLayer::new(
                    "demo:textures/hat.png",
                    &[Cuboid::new([0; 3], [8, 5, 6], [5, 3])],
                )],
            ];
            for layer in INVALID {
                assert_eq!(
                    MODEL.layers(layer).encode(&mut Vec::new()),
                    Err(RegistrationError::InvalidRenderer)
                );
            }
        }
        assert_eq!(&data[start..], expected);
    }
}
