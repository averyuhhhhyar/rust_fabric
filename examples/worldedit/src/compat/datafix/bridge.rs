// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! One bounded compound per call. Only the active JVM owns the component
//! codec, lookup provider and the randomized legacy villager fallback.
use super::{Fault, LIMIT, Services, migrate};
use fabric::java::{JByteArray, JObject, Java};

#[fabric::java_method(
    class = "com.sk89q.worldedit.coremc.internal.CoreMcDataFixer",
    name = "component"
)]
fn component(java: &mut Java, platform: &JObject<'_>, text: &str) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.coremc.internal.CoreMcDataFixer",
    name = "profession"
)]
fn profession(java: &mut Java) -> fabric::Result<i32> {}

struct Adapter<'j, 'env, 'local> {
    java: &'j mut Java<'env, 'local>,
    platform: JObject<'local>,
    failure: Option<fabric::FabricError>,
}

impl Services for Adapter<'_, '_, '_> {
    fn component(&mut self, text: &str) -> super::Result<String> {
        component(self.java, &self.platform, text).map_err(|e| {
            self.failure = Some(e);
            Fault::Invalid
        })
    }
    fn profession(&mut self) -> super::Result<i32> {
        profession(self.java).map_err(|e| {
            self.failure = Some(e);
            Fault::Invalid
        })
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.LegacyData")]
fn convert<'a>(
    java: &mut Java<'_, 'a>,
    kind: i32,
    source: i32,
    target: i32,
    platform: JObject<'a>,
    input: JObject<'a>,
) -> fabric::Result<JObject<'a>> {
    let array = java.env.cast_local::<JByteArray>(input)?;
    if array.len(java.env)? > LIMIT {
        return Err(fabric::FabricError::ParseFailed(
            "Oversized legacy compound".into(),
        ));
    }
    let bytes = java.env.convert_byte_array(&array)?;
    let mut adapter = Adapter {
        java,
        platform,
        failure: None,
    };
    let result = migrate(kind, source, target, &bytes, &mut adapter);
    if let Some(error) = adapter.failure {
        return Err(error);
    }
    // Valid roots start with TAG_Compound (10). Reserved prefixes retain
    // Java's public exception categories without exposing a mutable root.
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(Fault::Missing) => vec![0],
        Err(Fault::Identifier(id)) => [&[1], id.as_bytes()].concat(),
        Err(Fault::Uuid(id)) => [&[2], id.as_bytes()].concat(),
        Err(Fault::BadIndex) => vec![3],
        Err(Fault::ClassCast) => vec![4],
        Err(Fault::Invalid) => vec![5],
    };
    Ok(java.env.byte_array_from_slice(&bytes)?.into())
}
