// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Sponge v3 WriterUtil and ReaderUtil store entity coordinates relative to
//! the clipboard minimum. Relative coordinates are doubles, unlike the
//! integer offsets in the separate BlockEntities list.
use super::{Compound, Point, Value, compound, invalid, nbt};
use crate::{
    Result,
    extent::entities::{BUDGET, MAX_COUNT, Stored},
};

pub(super) fn encode(rows: &[Stored], minimum: Point) -> Result<Value> {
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
        out.push(Value::Compound(Compound::from([
            ("Id".into(), id),
            ("Pos".into(), Value::List(pos)),
            ("Data".into(), Value::Compound(data)),
        ])));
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

pub(super) fn decode(value: Option<Value>, minimum: Point) -> Result<Vec<Stored>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let Value::List(rows) = value else {
        return Err(invalid());
    };
    if rows.len() > MAX_COUNT {
        return Err(invalid());
    }
    let mut remaining = BUDGET;
    let mut out = Vec::with_capacity(rows.len());
    if rows.is_empty() {
        return Ok(out);
    }
    let mut scratch = vec![0u8; BUDGET];
    for row in rows {
        let mut row = compound(Some(row))?;
        let Some(Value::String(id)) = row.remove("Id") else {
            return Err(invalid());
        };
        if !resource(&id) {
            return Err(invalid());
        }
        let Some(Value::List(position)) = row.remove("Pos") else {
            return Err(invalid());
        };
        let [Value::Double(x), Value::Double(y), Value::Double(z)] = position.as_slice() else {
            return Err(invalid());
        };
        let position = [
            x + f64::from(minimum.x),
            y + f64::from(minimum.y),
            z + f64::from(minimum.z),
        ];
        let mut data = compound(row.remove("Data"))?;
        let Some(Value::List(angle)) = data.get("Rotation") else {
            return Err(invalid());
        };
        let [Value::Float(yaw), Value::Float(pitch)] = angle.as_slice() else {
            return Err(invalid());
        };
        let angle = [*yaw, *pitch];
        if position
            .iter()
            .any(|p| !p.is_finite() || *p < f64::from(i32::MIN) || *p >= f64::from(i32::MAX) + 1.)
            || angle.iter().any(|v| !v.is_finite())
        {
            return Err(invalid());
        }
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
        let records = decode(Some(encoded.clone()), min).unwrap();
        let (pos, rot, bytes) = records[0].raw();
        assert_eq!(pos, [-15.5, 63.25, -5.25]);
        assert_eq!(rot[1].to_bits(), (-0_f32).to_bits());
        let data: Compound = nbt::read(bytes).unwrap();
        assert_eq!(data["id"].as_str(), Some("minecraft:marker"));
        assert_eq!(encode(&records, min).unwrap(), encoded);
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
                Point::ZERO
            )
            .is_err()
        );
        assert!(decode(None, Point::ZERO).unwrap().is_empty());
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
            assert!(decode(Some(Value::List(vec![Value::Compound(row)])), Point::ZERO).is_err());
        }
    }
}
