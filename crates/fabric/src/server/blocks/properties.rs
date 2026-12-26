//! Query the legal property values of one registered block. No state table
//! is loaded, and resolving a key does not access any live chunk or entity.
use super::{Context, invalid};
use crate::Result;
use jni::{JValue, jni_sig, jni_str, objects::Auto};

/// Names are the canonical strings accepted inside a Minecraft block state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockProperty {
    pub name: String,
    pub values: Vec<String>,
}

// StateDefinition checks both names and values against [a-z0-9_]+. Newlines
// separate properties and tabs separate values without escaping or JNI calls.
fn decode(text: &str) -> Result<Vec<BlockProperty>> {
    text.lines()
        .map(|line| {
            let mut words = line.split('\t');
            let name = words.next().ok_or_else(invalid)?;
            let values: Vec<_> = words.map(str::to_owned).collect();
            if name.is_empty() || values.is_empty() || values.iter().any(String::is_empty) {
                return Err(invalid());
            }
            Ok(BlockProperty {
                name: name.to_owned(),
                values,
            })
        })
        .collect()
}

impl Context<'_, '_> {
    /// Return all properties of one block in a single call. Missing keys
    /// return None. A block without properties returns Some(empty).
    pub fn block_properties(&mut self, key: &str) -> Result<Option<Vec<BlockProperty>>> {
        if !fabric_bindings::SERVER_BLOCK_PROPERTIES {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.block_properties]__");
        }
        let key = Auto::new(self.env.new_string(key)?);
        let output = self
            .env
            .call_method(
                self.raw,
                jni_str!("blockProperties"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        if output.is_null() {
            return Ok(None);
        }
        decode(&self.string(output)?).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_rows_keep_value_order_and_reject_truncated_fields() {
        assert!(decode("").unwrap().is_empty());
        let properties = decode("half\ttop\tbottom\nwaterlogged\ttrue\tfalse\n").unwrap();
        assert_eq!(properties[0].name, "half");
        assert_eq!(properties[0].values, ["top", "bottom"]);
        assert_eq!(properties[1].name, "waterlogged");
        assert_eq!(properties[1].values, ["true", "false"]);
        for bad in ["half", "axis\t", "\tx", "x\ty\n\n", "part\t\tz"] {
            assert!(decode(bad).is_err());
        }
    }
}
