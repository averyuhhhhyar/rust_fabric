//! Fabric replaces each screen's events immediately before BEFORE_INIT.
//! Combine the one static hook and any explicit BEFORE_INIT observer, then
//! install only the selected per-screen adapters. Keep no screen references.
use super::{BTreeMap, Plan, Write, adapter};

/// Return the active event bits and append a helper to the client class only
/// when the mod selects per-screen callbacks. NativeBridge.install serializes
/// registration. Client initialization needs one volatile read for the cohort.
pub fn screen_adapters(plan: &Plan, helpers: &mut Vec<String>) -> BTreeMap<i32, i32> {
    let mut bits = BTreeMap::new();
    let mut registrations = String::new();
    for event in plan.events.iter().filter(|e| e.screen_factory.is_some()) {
        let bit = 1i32 << bits.len();
        bits.insert(event.id, bit);
        let action = adapter(event, plan.layout);
        writeln!(
            registrations,
            "                    if ((active & {bit}) != 0) {action}"
        )
        .unwrap();
    }
    if bits.is_empty() {
        return bits;
    }
    if let Some(before) = plan
        .events
        .iter()
        .find(|e| e.family() == "ScreenEvents" && e.name == "BEFORE_INIT")
    {
        let bit = 1i32 << bits.len();
        bits.insert(before.id, bit);
        let objects = ", null".repeat(plan.layout.objects - 2);
        let scalars = ", 0L".repeat(plan.layout.scalars - 2);
        writeln!(registrations,"                    if ((active & {bit}) != 0) fire({}, client, screen{objects}, width, height{scalars});",before.id).unwrap();
    }
    helpers.push(format!(r#"        private static volatile int screenMask;
        private static void enableScreen(int bit) {{
            if (screenMask == 0) {{
                net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.BEFORE_INIT.register((client, screen, width, height) -> {{
                    if (client == null || !client.isSameThread()) return;
                    int active = screenMask;
{registrations}                }});
            }}
            screenMask |= bit;
        }}"#));
    bits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Mode, Selection};

    #[test]
    fn sparse_factories_join_an_explicit_initializer_only_when_selected() -> anyhow::Result<()> {
        let mut helpers = vec![];
        let plan = |names: &[&str]| {
            Selection::new(
                Mode::Selected,
                names.iter().map(|n| format!("event.{n}")).collect(),
            )
            .plan()
        };
        let before = "ScreenEvents.BEFORE_INIT";
        let key = "ScreenKeyboardEvents.ALLOW_KEY_PRESS";
        let scroll = "ScreenMouseEvents.AFTER_MOUSE_SCROLL";
        assert!(screen_adapters(&plan(&[before])?, &mut helpers).is_empty());
        assert!(helpers.is_empty());
        let one = plan(&[key])?;
        assert_eq!((one.layout.objects, one.layout.scalars), (2, 0));
        assert_eq!(screen_adapters(&one, &mut helpers).len(), 1);
        let source = helpers.pop().unwrap();
        assert_eq!(source.matches(".register(").count(), 2);
        assert_eq!(source.matches("fire(").count(), 1);
        assert!(source.contains("allowKeyPress(screen)"));
        assert!(!source.contains("ScreenMouseEvents"));
        let mixed = plan(&[scroll, key, before])?;
        assert_eq!((mixed.layout.objects, mixed.layout.scalars), (2, 4));
        let bits = screen_adapters(&mixed, &mut helpers);
        assert_eq!(bits.len(), 3);
        let source = helpers.pop().unwrap();
        assert_eq!(source.matches("BEFORE_INIT.register(").count(), 1);
        assert_eq!(source.matches("fire(").count(), 3);
        assert_eq!(source.matches("Double.doubleToRawLongBits").count(), 4);
        assert!(source.contains("a5 ? Boolean.TRUE : null"));
        Ok(())
    }
}
