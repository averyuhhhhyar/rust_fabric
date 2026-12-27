// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Sponge v2 flattens entities and keeps absolute positions. Version 3
//! stores data separately and positions relative to the clipboard minimum.
use super::{Compound, Point, Value, compound, invalid, nbt};
use crate::{
    Result,
    extent::entities::{BUDGET, MAX_COUNT, Stored},
};

pub(super) fn encode(rows: &[Stored], minimum: Option<Point>) -> Result<Value> {
    let relative = minimum.is_some();
    let minimum = minimum.unwrap_or(Point::ZERO);
    let mut remaining = BUDGET;
    if rows.len() > MAX_COUNT {
        return Err(invalid());
    }
    let mut out = Vec::with_capacity(rows.len());
    for entry in rows {
        let (position, angle, raw) = entry.raw();
        remaining = remaining.checked_sub(56 + raw.len()).ok_or_else(invalid)?;
        let mut data: Compound = nbt::read(raw)?;
        let Some(id @ Value::String(_)) = data.remove("id") else {
            return Err(invalid());
        };
        data.insert(
            "Rotation".into(),
            Value::List(angle.into_iter().map(Value::Float).collect()),
        );
        let pos = position
            .into_iter()
            .zip([minimum.x, minimum.y, minimum.z])
            .map(|(p, base)| Value::Double(p - f64::from(base)))
            .collect();

        let mut row = if relative {
            Compound::from([("Data".into(), Value::Compound(data))])
        } else {
            data
        };
        row.insert("Id".into(), id);
        row.insert("Pos".into(), Value::List(pos));
        out.push(Value::Compound(row));
    }
    Ok(Value::List(out))
}

fn resource(id: &str) -> bool {
    let valid = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_.-".contains(&c);
    let Some((namespace, path)) = id.split_once(':') else {
        return false;
    };
    !namespace.is_empty()
        && !path.is_empty()
        && namespace.bytes().all(valid)
        && path.bytes().all(|c| c == b'/' || valid(c))
}

pub(super) fn decode(value: Option<Value>, minimum: Option<Point>) -> Result<Vec<Stored>> {
    let format = minimum.map_or(Format::Sponge2, Format::Sponge3);
    rows(value, format)
}

pub(super) fn alpha(value: Option<Value>) -> Result<Vec<Stored>> {
    rows(value, Format::Alpha)
}

enum Format {
    Alpha,
    Sponge2,
    Sponge3(Point),
}

fn position(value: Option<&Value>, minimum: Point) -> Result<[f64; 3]> {
    let Some(Value::List(position)) = value else {
        return Err(invalid());
    };
    let [Value::Double(x), Value::Double(y), Value::Double(z)] = position.as_slice() else {
        return Err(invalid());
    };
    let point = [
        x + f64::from(minimum.x),
        y + f64::from(minimum.y),
        z + f64::from(minimum.z),
    ];
    if point
        .iter()
        .any(|p| !p.is_finite() || *p < f64::from(i32::MIN) || *p >= f64::from(i32::MAX) + 1.)
    {
        return Err(invalid());
    }
    Ok(point)
}

// DataFixer can move an old Riding compound to the root. The upgraded
// location, not the input rider's position, is the placement for that row.
pub(super) fn upgraded_position(data: &Compound) -> Result<[f64; 3]> {
    if !data.get("id").and_then(Value::as_str).is_some_and(resource) {
        return Err(invalid());
    }
    position(data.get("Pos"), Point::ZERO)
}

pub(super) fn rotation(data: &Compound) -> Result<[f32; 2]> {
    let Some(Value::List(angle)) = data.get("Rotation") else {
        return Err(invalid());
    };
    let [Value::Float(yaw), Value::Float(pitch)] = angle.as_slice() else {
        return Err(invalid());
    };
    if !yaw.is_finite() || !pitch.is_finite() {
        return Err(invalid());
    }
    Ok([*yaw, *pitch])
}

fn rows(value: Option<Value>, format: Format) -> Result<Vec<Stored>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let Value::List(rows) = value else {
        return Err(invalid());
    };
    if rows.len() > MAX_COUNT {
        return Err(invalid());
    }
    let (id_key, minimum) = match format {
        Format::Alpha => ("id", Point::ZERO),
        Format::Sponge2 => ("Id", Point::ZERO),
        Format::Sponge3(minimum) => ("Id", minimum),
    };
    let mut remaining = BUDGET;
    let mut out = Vec::with_capacity(rows.len());
    if rows.is_empty() {
        return Ok(out);
    }
    let mut scratch = vec![0u8; BUDGET];
    for row in rows {
        let mut row = compound(Some(row))?;
        let Some(Value::String(id)) = row.remove(id_key) else {
            return Err(invalid());
        };
        // Pre-1.13 names such as ArmorStand are not resource identifiers.
        // Resolve them through the data fixer, then validate the new ID.
        if id.is_empty()
            || id.contains('\0')
            || (!matches!(format, Format::Alpha) && !resource(&id))
        {
            return Err(invalid());
        }
        let position = position(row.get("Pos"), minimum)?;
        let mut data = match format {
            Format::Alpha => row,
            Format::Sponge2 => {
                row.remove("Pos");
                row
            }
            Format::Sponge3(_) => compound(row.remove("Data"))?,
        };
        let angle = rotation(&data)?;
        data.insert("id".into(), Value::String(id));
        remaining = remaining.checked_sub(56).ok_or_else(invalid)?;
        let len = {
            let mut writer = std::io::Cursor::new(&mut scratch[..remaining]);
            fastnbt::to_writer(&mut writer, &data).map_err(|_| invalid())?;
            writer.position() as usize
        };
        remaining -= len;
        out.push(Stored::new(position, angle, scratch[..len].into()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::transform::Transform;

    fn sample() -> Value {
        Value::Compound(Compound::from([
            ("Id".into(), Value::String("minecraft:marker".into())),
            (
                "Pos".into(),
                Value::List([0.5, 1.25, 1.75].map(Value::Double).into()),
            ),
            (
                "Data".into(),
                Value::Compound(Compound::from([
                    (
                        "Rotation".into(),
                        Value::List([0., -0.].map(Value::Float).into()),
                    ),
                    (
                        "Tags".into(),
                        Value::List(vec![Value::String("fixture".into())]),
                    ),
                ])),
            ),
        ]))
    }
    #[test]
    fn relative_position_and_rotation_are_independent_of_private_payload() {
        let min = Point::new(-16, 62, -7);
        let encoded = Value::List(vec![sample()]);
        let records = decode(Some(encoded.clone()), Some(min)).unwrap();
        let (pos, rot, bytes) = records[0].raw();
        assert_eq!(pos, [-15.5, 63.25, -5.25]);
        assert_eq!(rot[1].to_bits(), (-0_f32).to_bits());
        let data: Compound = nbt::read(bytes).unwrap();
        assert_eq!(data["id"].as_str(), Some("minecraft:marker"));
        assert_eq!(encode(&records, Some(min)).unwrap(), encoded);
        let flat = encode(&records, None).unwrap();
        let Value::List(entries) = &flat else {
            panic!()
        };
        let Value::Compound(row) = &entries[0] else {
            panic!()
        };
        assert!(!row.contains_key("Data") && !row.contains_key("id"));
        assert_eq!(row["Pos"], Value::List(pos.map(Value::Double).into()));
        assert!(row.contains_key("Rotation") && row.contains_key("Tags"));
        let from_v2 = decode(Some(flat), None).unwrap();
        assert_eq!(encode(&from_v2, Some(min)).unwrap(), encoded);
        let turned =
            Stored::from_clipboard(&records, &[], min, Transform::default().rotate(90., 0., 0.))
                .unwrap();
        let (pos, rot, _) = turned[0].raw();
        assert_eq!(pos, [-16.75, 63.25, -6.5]);
        assert_eq!(rot[0], 90.);
    }

    #[test]
    fn count_nan_id_and_trait_shape_are_checked() {
        assert!(
            decode(
                Some(Value::List(vec![sample(); MAX_COUNT + 1])),
                Some(Point::ZERO)
            )
            .is_err()
        );
        assert!(decode(None, Some(Point::ZERO)).unwrap().is_empty());
        for (key, value) in [
            ("Pos", Value::List(vec![Value::Double(f64::NAN); 3])),
            ("Pos", Value::List(vec![Value::Float(0.); 3])),
            ("Id", Value::String("not a key".into())),
            ("Data", Value::Compound(Compound::new())),
            (
                "Data",
                Value::Compound(Compound::from([(
                    "Rotation".into(),
                    Value::List(vec![Value::Float(f32::INFINITY); 2]),
                )])),
            ),
        ] {
            let mut row = compound(Some(sample())).unwrap();
            row.insert(key.into(), value);
            assert!(
                decode(
                    Some(Value::List(vec![Value::Compound(row)])),
                    Some(Point::ZERO)
                )
                .is_err()
            );
        }
    }
}
