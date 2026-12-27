//! Final checks for framework-generated sources. Authored Java files bypass
//! the template renderer and may contain literal examples of this syntax.

use anyhow::{Result, bail};

/// Catch disabled sections and misspelled substitutions before javac.
/// A forgotten marker inside a Java string or a comment can compile cleanly.
pub(super) fn check(class: &str, source: &str) -> Result<()> {
    for (line_number, line) in source.lines().enumerate() {
        if !line.contains('@') {
            continue;
        }
        let line = line.trim_start();
        if line.starts_with("// @if ") || line.trim_end() == "// @end" {
            bail!(
                "{class} has an unprocessed template directive on line {}: {line}",
                line_number + 1
            );
        }
        // Only consider text bounded by two markers. Java annotations and
        // ordinary identifiers may appear on the same line as a substitution.
        for part in line.split_inclusive('@').skip(1) {
            if let Some(key) = part.strip_suffix('@')
                && key.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                && key
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            {
                bail!(
                    "{class} has an unresolved @{key}@ on line {}",
                    line_number + 1
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotations_can_share_a_line() -> Result<()> {
        check(
            "Test",
            "@Override @Nullable String id() { return \"info@example.com\"; }",
        )?;
        check("Test", "    @Inject(method = \"test\", at = @At(\"HEAD\"))")?;
        check("Test", "String mail = \"@value@\"; // @param")?;
        Ok(())
    }

    #[test]
    fn substituted_identifiers_and_strings_must_be_complete() {
        for (line, token) in [
            ("@Override String id() { return \"@ID@\"; }", "@ID@"),
            ("private void rf$@UNIQUE@$ready() {}", "@UNIQUE@"),
            ("@A@@B@", "@A@"),
            ("// @MASK_WORD2@", "@MASK_WORD2@"),
            ("    // @if item", "@if"),
            ("  // @end   ", "@end"),
        ] {
            let error = check("Snippet", &format!("// heading\n{line}"))
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("Snippet") && error.contains("line 2") && error.contains(token),
                "{error}"
            );
        }
    }
}
