//! Permission callbacks may run concurrently. Only copied fields reach the listener.
use fabric::event::{PermissionEvents, PermissionKind, PermissionValue, SubjectKind};

const PLAYER: u128 = 0xedcb_a987_6543_210f_8abc_def0_1234_5678;
const NAME: &str = "Joueur🧩";

pub(super) fn register() {
    use PermissionKind::{Boolean, Custom, Integer, Text};

    PermissionEvents::ON_REQUEST.register(|subject, key| {
        if subject.uuid != PLAYER || subject.name != Some(NAME) {
            return Ok(None);
        }
        assert_eq!(subject.kind, SubjectKind::Player);
        assert_eq!(subject.vanilla_level, 2);
        Ok(match (key.id, key.kind) {
            ("rf:allow", Boolean) => Some(PermissionValue::Boolean(true)),
            ("rf:deny", Boolean) => Some(PermissionValue::Boolean(false)),
            ("rf:limit", Integer) => Some(PermissionValue::Integer(0)),
            ("rf:label", Text) => Some(PermissionValue::Text(format!("{NAME}\0原"))),
            ("rf:validated", Custom) => Some(PermissionValue::Text("checked".into())),
            _ => None,
        })
    });
    PermissionEvents::ON_REQUEST.register(|subject, key| {
        if subject.uuid != PLAYER || subject.name != Some(NAME) {
            return Ok(None);
        }
        Ok(match (key.id, key.kind) {
            ("rf:next", Integer) => Some(PermissionValue::Integer(i32::MIN)),
            ("rf:deny", Boolean) => Some(PermissionValue::Boolean(true)),
            ("rf:limit", Integer) => Some(PermissionValue::Integer(1)),
            _ => None,
        })
    });
    PermissionEvents::PREPARE_OFFLINE_PLAYER
        .register(|subject| Ok((subject.uuid == PLAYER).then(|| "first".to_owned())));
    PermissionEvents::PREPARE_OFFLINE_PLAYER.register(|_| Ok(None));
    PermissionEvents::PREPARE_OFFLINE_PLAYER.register(|subject| {
        Ok((subject.uuid == PLAYER && subject.name.is_none()).then(|| NAME.to_owned()))
    });
}
