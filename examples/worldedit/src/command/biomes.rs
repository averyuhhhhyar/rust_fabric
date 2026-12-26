// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BiomeCommands.setBiome and replaceBiome. Keep the active registry local
//! to this call. A server or data pack reload can replace any dynamic key.
use super::{Arguments, Call};
use crate::{
    Error, Result, edit_session::biomes::Filter, math::BlockVector3 as Point, regions::CuboidRegion,
};
use fabric::server::biomes::Biome;

fn lookup<'a>(keys: &'a [Biome], raw: &str) -> Option<&'a Biome> {
    keys.iter()
        .find(|key| key.key() == raw || key.key().strip_prefix("minecraft:") == Some(raw))
}

fn resolve<'a>(keys: &'a [Biome], raw: &str) -> Result<&'a Biome> {
    lookup(keys, &raw.to_lowercase()).ok_or_else(|| {
        Error::bad_value(
            "<target>",
            format!("Not a valid biome type: {raw}"),
            "any biome type",
        )
    })
}

fn biome_filter(keys: &[Biome], input: &str) -> Option<Result<Filter>> {
    let positive = input.trim_start_matches('!');
    let invert = !(input.len() - positive.len()).is_multiple_of(2);
    let values = positive.strip_prefix('$')?;
    let mut accepted = Vec::new();
    for name in values.split(',') {
        let Some(key) = lookup(keys, name) else {
            return Some(Err(Error::bad_value(
                "<from>",
                format!("Biome name '{name}' was not recognized."),
                "any mask",
            )));
        };
        accepted.push(key.clone());
    }
    Some(Ok(Filter::Biomes { accepted, invert }))
}

pub(super) fn edit(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let keys = call.source.biomes()?;
    let filter = if call.literal == "/replacebiome" {
        let from = args.required("<from>")?;
        if let Some(biomes) = biome_filter(&keys, from) {
            biomes?
        } else {
            Filter::Blocks(call.mask(from, "<from>")?)
        }
    } else {
        Filter::All
    };
    let target = resolve(&keys, args.required("<target>")?)?;
    args.finish()?;
    let region = if args.flag('p') {
        if !call.is_player {
            return Err(Error::message(
                "Command sender must be present in the world to use the -p flag.",
            ));
        }
        let p = Point::floor(call.pos);
        CuboidRegion::new(p, p)
    } else {
        call.region()?
    };
    let mut changed = 0;
    call.edit(|session| {
        changed = session.replace_biomes(region, filter, target)?;
        Ok(())
    })?;
    call.info(format!(
        "Biomes were changed for approximately {changed} blocks."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_resolve_from_the_live_registry_without_assuming_indices() {
        let keys = ["custom:plains", "minecraft:desert", "minecraft:plains"]
            .map(|key| Biome::from_key(key).unwrap());
        assert_eq!(resolve(&keys, "PLAINS").unwrap(), &keys[2]);
        assert_eq!(resolve(&keys, "custom:plains").unwrap(), &keys[0]);
        assert!(resolve(&keys[..1], "plains").is_err());
        assert!(biome_filter(&keys, "minecraft:desert").is_none());
        assert!(biome_filter(&keys, "$custom:missing").unwrap().is_err());
        assert!(
            matches!(biome_filter(&keys,"!$custom:plains,desert"),Some(Ok(Filter::Biomes{accepted,invert:true})) if accepted==keys[..2])
        );
    }
}
