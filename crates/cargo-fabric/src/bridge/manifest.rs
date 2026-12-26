//! Cargo owns the main JAR manifest. Keep ordinary Fabric mods byte-for-byte
//! unchanged when no Java launcher or mapping metadata is requested.
use anyhow::{Context, Result, ensure};
use serde_json::Value;

pub(super) const PATH: &str = "META-INF/MANIFEST.MF";

// The JAR specification counts encoded bytes, excluding the line terminator.
// A continuation line spends its first byte on a mandatory leading space.
fn header(output: &mut Vec<u8>, key: &str, value: &str) {
    output.extend_from_slice(key.as_bytes());
    output.extend_from_slice(b": ");
    let first = value.len().min(72 - key.len() - 2);
    let (line, rest) = value.as_bytes().split_at(first);
    output.extend_from_slice(line);
    for chunk in rest.chunks(71) {
        output.extend_from_slice(b"\r\n ");
        output.extend_from_slice(chunk);
    }
    output.extend_from_slice(b"\r\n");
}

pub(super) fn encode(settings: &Value, contains: impl FnOnce(&str) -> bool) -> Result<Vec<u8>> {
    let mut bytes = b"Manifest-Version: 1.0\r\n".to_vec();
    if let Some(main) = settings.get("main-class") {
        let class = main
            .as_str()
            .context("metadata.fabric.main-class must be a Java binary class name")?;
        ensure!(
            crate::hooks::class_name(class) && class.len() <= u16::MAX as usize,
            "invalid metadata.fabric.main-class {class:?}"
        );
        // The JDK can resolve inherited and instance main methods. Checking
        // for one hard-coded descriptor here would reject valid Java 25 apps.
        let path = format!("{}.class", class.replace('.', "/"));
        ensure!(contains(&path), "missing main-class {class} in the mod JAR");
        header(&mut bytes, "Main-Class", class);
    }
    if let Some(namespace) = settings.get("mapping-namespace") {
        ensure!(
            namespace.as_str() == Some("official"),
            "metadata.fabric.mapping-namespace must be \"official\" for this target"
        );
        header(&mut bytes, "Fabric-Mapping-Namespace", "official");
    }
    bytes.extend_from_slice(b"\r\n");
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn preserves_default_and_writes_only_selected_headers() -> Result<()> {
        assert_eq!(
            encode(&Value::Null, |_| false)?,
            b"Manifest-Version: 1.0\r\n\r\n"
        );
        let input = json!({"mapping-namespace":"official"});
        assert_eq!(
            encode(&input, |_| false)?,
            b"Manifest-Version: 1.0\r\nFabric-Mapping-Namespace: official\r\n\r\n"
        );
        let both = json!({"main-class":"app.Outer$Launch","mapping-namespace":"official"});
        assert_eq!(
            encode(&both, |name| name == "app/Outer$Launch.class")?,
            b"Manifest-Version: 1.0\r\nMain-Class: app.Outer$Launch\r\nFabric-Mapping-Namespace: official\r\n\r\n"
        );
        Ok(())
    }

    #[test]
    fn wraps_long_headers_at_the_byte_limit() -> Result<()> {
        for len in [59, 60, 61, 130, 131, 132, 260] {
            let class = format!("app.{}", "A".repeat(len - 4));
            let input = json!({"main-class":class});
            let raw = String::from_utf8(encode(&input, |_| true)?)?;
            assert!(raw.split("\r\n").all(|line| line.len() <= 72));
            assert_eq!(
                raw.replace("\r\n ", ""),
                format!("Manifest-Version: 1.0\r\nMain-Class: {class}\r\n\r\n")
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_bad_paths_unavailable_classes_and_extra_headers() {
        for value in [
            json!("example.\nMain-Class: x.Y"),
            json!("example.Entry\r\n Class-Path: other.jar"),
            json!("example/Entry"),
            json!("example..Entry"),
            json!("app.9Entry"),
            json!(["example.Entry"]),
            json!(format!("app.{}", "A".repeat(65536))),
        ] {
            assert!(encode(&json!({"main-class":value}), |_| true).is_err());
        }
        for value in [
            json!("named"),
            json!("official\nMain-Class: x.Y"),
            json!(true),
        ] {
            assert!(encode(&json!({"mapping-namespace":value}), |_| true).is_err());
        }
        assert!(encode(&json!({"main-class":"app.Entry"}), |_| false).is_err());
    }
}
