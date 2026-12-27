//! Fabric permission and fallback semantics. The wire discriminants used by
//! the dispatcher are independent of Java enum ordinals and serialized names.
use super::{EventResult, TriState};
use crate::{Result, java::Java};
use jni::{
    JValue, jni_sig, jni_str,
    objects::{Auto, JString},
};

impl From<bool> for TriState {
    fn from(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }
}

impl From<Option<bool>> for TriState {
    fn from(value: Option<bool>) -> Self {
        value.map_or(Self::Default, Self::from)
    }
}

impl From<TriState> for Option<bool> {
    fn from(value: TriState) -> Self {
        value.get_boxed()
    }
}

impl TriState {
    /// Fabric's primitive boolean conversion. Both false and default read as false.
    pub const fn get(self) -> bool {
        matches!(self, Self::True)
    }

    /// Preserve the difference between an explicit false and deferring.
    pub const fn get_boxed(self) -> Option<bool> {
        match self {
            Self::Default => None,
            Self::True => Some(true),
            Self::False => Some(false),
        }
    }

    pub const fn or_else(self, fallback: bool) -> bool {
        match self.get_boxed() {
            None => fallback,
            Some(answer) => answer,
        }
    }

    /// Compute a fallback only if no callback made a decision.
    pub fn or_else_get(self, fallback: impl FnOnce() -> bool) -> bool {
        self.get_boxed().unwrap_or_else(fallback)
    }

    /// A mapper can itself yield no result, as in Fabric's nullable BooleanFunction.
    pub fn map<T>(self, map: impl FnOnce(bool) -> Option<T>) -> Option<T> {
        self.get_boxed().and_then(map)
    }

    /// Rust equivalent of TriState.orElseThrow, retaining the caller's error type.
    pub fn ok_or_else<E>(self, error: impl FnOnce() -> E) -> std::result::Result<bool, E> {
        self.get_boxed().ok_or_else(error)
    }

    pub const fn serialized_name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::True => "true",
            Self::False => "false",
        }
    }

    /// Read the JVM property on the calling game thread. An unset property is
    /// Default and a present property is true only if its value equals "true"
    /// ignoring ASCII case. Read once when the option changes, outside hot loops.
    pub fn from_system_property(java: &mut Java<'_, '_>, name: &str) -> Result<Self> {
        let key = Auto::new(java.env.new_string(name)?);
        let value = java
            .env
            .call_static_method(
                jni_str!("java/lang/System"),
                jni_str!("getProperty"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(Self::Default);
        }
        let value = Auto::new(java.env.cast_local::<JString>(value)?);
        Ok(Self::from(
            value.try_to_string(java.env)?.eq_ignore_ascii_case("true"),
        ))
    }
}

impl EventResult {
    /// Decide whether to proceed after all callbacks, with permission by default.
    pub const fn allow_action(self) -> bool {
        self.allow_action_or(true)
    }

    /// Pass uses the supplied vanilla decision. Allow and Deny override it.
    pub const fn allow_action_or(self, pass: bool) -> bool {
        match self {
            Self::Allow => true,
            Self::Deny => false,
            Self::Pass => pass,
        }
    }

    pub const fn serialized_name(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn nullable_and_strict_decisions_keep_the_three_wire_values() {
        let choices = [
            (None, TriState::Default, "default"),
            (Some(true), TriState::True, "true"),
            (Some(false), TriState::False, "false"),
        ];
        for (wire, (boxed, state, name)) in choices.into_iter().enumerate() {
            assert_eq!(state as usize, wire);
            assert_eq!(TriState::from(boxed), state);
            assert_eq!(Option::<bool>::from(state), boxed);
            assert_eq!(state.get(), boxed.unwrap_or_default());
            assert_eq!(state.serialized_name(), name);
            let called = Cell::new(false);
            assert_eq!(
                state.map(|value| {
                    called.set(true);
                    Some(!value)
                }),
                boxed.map(|b| !b)
            );
            assert_eq!(called.get(), boxed.is_some());
            assert_eq!(state.map(|_| None::<u8>), None);
            called.set(false);
            assert_eq!(
                state.ok_or_else(|| {
                    called.set(true);
                    "missing"
                }),
                boxed.ok_or("missing")
            );
            assert_eq!(called.get(), boxed.is_none());
            for default in [false, true] {
                called.set(false);
                let expected = boxed.unwrap_or(default);
                assert_eq!(state.or_else(default), expected);
                assert_eq!(
                    state.or_else_get(|| {
                        called.set(true);
                        default
                    }),
                    expected
                );
                assert_eq!(called.get(), boxed.is_none());
            }
        }
    }

    #[test]
    fn pass_is_the_only_result_that_depends_on_vanilla() {
        use EventResult::{Allow, Deny, Pass};
        for (wire, (result, name, allow, deny)) in [
            (Pass, "pass", true, false),
            (Allow, "allow", true, true),
            (Deny, "deny", false, false),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(result as usize, wire);
            assert_eq!(result.serialized_name(), name);
            assert_eq!(result.allow_action(), allow);
            assert_eq!(result.allow_action_or(true), allow);
            assert_eq!(result.allow_action_or(false), deny);
        }
    }
}
