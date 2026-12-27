// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Wire shapes accepted from JVM selection events. Keep version floors in
//! sync with the region selector and the existing CUI registration.

pub(super) fn supported(version: i32, packet: &str) -> bool {
    if packet.len() > 1024 {
        return false;
    }
    let Some((kind, values)) = packet.split_once('|') else {
        return false;
    };
    let mut fields = values.split('|');
    let mut integers = |n| (0..n).all(|_| fields.next().is_some_and(|v| v.parse::<i32>().is_ok()));
    match kind {
        "s" => match values {
            "cuboid" | "polygon2d" => true,
            "ellipsoid" | "cylinder" => version >= 1,
            "polyhedron" => version >= 3,
            _ => false,
        },
        "p" | "p2" => {
            integers(if kind == "p" { 4 } else { 3 })
                && fields.next().is_some_and(|v| v.parse::<i64>().is_ok())
                && fields.next().is_none()
        }
        "mm" => integers(2) && fields.next().is_none(),
        "e" => version >= 1 && integers(4) && fields.next().is_none(),
        "cyl" => {
            version >= 1
                && integers(3)
                && (0..2).all(|_| {
                    fields
                        .next()
                        .is_some_and(|v| v.parse::<f64>().is_ok_and(f64::is_finite))
                })
                && fields.next().is_none()
        }
        "poly" => version >= 3 && integers(3) && fields.all(|v| v.parse::<i32>().is_ok()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::supported;

    #[test]
    fn legacy_and_negotiated_events_are_versioned_and_bounded() {
        for text in [
            "s|cuboid",
            "s|polygon2d",
            "p|0|-1|32|-6|9223372036854775807",
            "p2|0|15|-6|-1",
            "mm|-64|319",
        ] {
            assert!(supported(-1, text), "{text}");
        }
        for text in [
            "s|ellipsoid",
            "s|cylinder",
            "e|1|15|3|4",
            "cyl|-1|5|0|3.0|2.5",
        ] {
            assert!(!supported(0, text), "{text}");
            assert!(supported(1, text), "{text}");
        }
        for text in ["s|polyhedron", "poly|0|1|2", "poly|0|1|2|3"] {
            assert!(!supported(2, text), "{text}");
            assert!(supported(3, text), "{text}");
        }
        let full = format!("poly{}", "|1".repeat(510));
        assert!(supported(4, &full));
        assert!(!supported(4, &format!("{full}2")));
        for text in [
            "",
            "v|4",
            "s|cuboid|",
            "s|foreign",
            "e|0",
            "mm|4|",
            "mm|1|2|3",
            "poly|0|1",
            "p2|0|1|9|9223372036854775808",
            "cyl|0|0|0|NaN|1",
            "p|0|1|1|1|1\n",
        ] {
            assert!(!supported(4, text), "{text}");
        }
    }
}
