// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Clipboard API copies carry positions, angles and named NBT roots only.
//! The JNI peer never supplies a trusted live identity or a rider count.
use super::{BUDGET, MAX_COUNT, Snapshot, Stored, take};
use crate::extent::{clipboard::BlockArrayClipboard, schematic::nbt};

fn records(data: &BlockArrayClipboard) -> impl Iterator<Item = &Snapshot> {
    data.stored
        .iter()
        .map(|item| &item.0)
        .chain(&data.occupants)
}

fn valid(position: [f64; 3], yaw: f32, pitch: f32) -> bool {
    position.into_iter().all(|p| p.is_finite()) && yaw.is_finite() && pitch.is_finite()
}

pub(crate) fn size(data: &BlockArrayClipboard) -> Option<usize> {
    if data.stored.len() + data.occupants.len() > MAX_COUNT {
        return None;
    }
    transfer_size(records(data))
}

fn transfer_size<'a>(rows: impl Iterator<Item = &'a Snapshot>) -> Option<usize> {
    let mut size = 0;
    for row in rows {
        if row.key.is_some()
            || !row.riders.is_empty()
            || row.incomplete
            || !valid(row.position, row.yaw, row.pitch)
        {
            return None;
        }
        size += 36 + row.tag.len();
        if size > BUDGET {
            return None;
        }
    }
    Some(size)
}

pub(crate) fn write(data: &BlockArrayClipboard, mut output: &mut [u8]) -> std::io::Result<()> {
    send(records(data), &mut output)
}

pub(crate) fn append(stored: &[Stored], output: &mut Vec<u8>) -> Option<()> {
    if stored.len() > MAX_COUNT {
        return None;
    }
    let rows = stored.iter().map(|entry| &entry.0);
    output.try_reserve(transfer_size(rows.clone())?).ok()?;
    send(rows, output).ok()
}

fn send<'a>(
    rows: impl Iterator<Item = &'a Snapshot>,
    output: &mut impl std::io::Write,
) -> std::io::Result<()> {
    for row in rows {
        for value in row.position {
            output.write_all(&value.to_be_bytes())?;
        }
        output.write_all(&row.yaw.to_be_bytes())?;
        output.write_all(&row.pitch.to_be_bytes())?;
        output.write_all(&(row.tag.len() as u32).to_be_bytes())?;
        output.write_all(&row.tag)?;
    }
    Ok(())
}

pub(crate) fn read(mut input: &[u8]) -> Option<Vec<Stored>> {
    if input.len() > BUDGET {
        return None;
    }
    let mut items = vec![];
    while !input.is_empty() {
        if items.len() >= MAX_COUNT {
            return None;
        }
        let mut coordinate = || Some(f64::from_be_bytes(take(&mut input).ok()?));
        let point = [coordinate()?, coordinate()?, coordinate()?];
        let yaw = f32::from_be_bytes(take(&mut input).ok()?);
        let pitch = f32::from_be_bytes(take(&mut input).ok()?);
        if !valid(point, yaw, pitch) {
            return None;
        }
        let length = u32::from_be_bytes(take(&mut input).ok()?) as usize;
        let tag = input.split_off(..length)?;
        nbt::validate(tag).ok()?;
        items.push(Stored::new(point, [yaw, pitch], tag.into()));
    }
    Some(items)
}
