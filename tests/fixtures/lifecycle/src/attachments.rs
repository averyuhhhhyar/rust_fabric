//! Exercise server-owned data without retaining player or entity references.
use fabric::{
    content::{AttachmentChange, AttachmentOptions, EntityAttachment, RegistrationError},
    event::{PlayerPickItemEvents, ServerPlayerEvents},
};

use std::cell::RefCell;

thread_local! {
    static VISITS: RefCell<Vec<AttachmentChange<i32>>> = const {RefCell::new(Vec::new())};
    static FLAGS: RefCell<Vec<AttachmentChange<bool>>> = const {RefCell::new(Vec::new())};
}

pub fn register() {
    let persistent = AttachmentOptions::new().persistent();
    let (visits, scores) = EntityAttachment::<i32>::register_observed(
        "rustfabric_lifecycle:visits",
        persistent.copy_on_death(),
        |change| VISITS.with_borrow_mut(|rows| rows.push(change)),
    )
    .unwrap();
    let (flag, flags) = EntityAttachment::<bool>::register_observed(
        "rustfabric_lifecycle:flag",
        persistent,
        |change| FLAGS.with_borrow_mut(|rows| rows.push(change)),
    )
    .unwrap();
    let receipt = EntityAttachment::<i32>::register(
        "rustfabric_lifecycle:observer",
        AttachmentOptions::new(),
    )
    .unwrap();
    let session = EntityAttachment::<bool>::register(
        "rustfabric_lifecycle:session",
        AttachmentOptions::new(),
    )
    .unwrap();
    assert_eq!(
        EntityAttachment::<bool>::register("rustfabric_lifecycle:visits", persistent),
        Err(RegistrationError::Duplicate)
    );
    ServerPlayerEvents::JOIN.register_local(move |player| {
        let old = visits.get(player)?;
        assert_eq!(session.set(player, true)?, None);
        assert_eq!(flag.set(player, false)?, old.map(|_| false));
        assert_eq!(
            visits.set(player, old.unwrap_or_default().saturating_add(1))?,
            old
        );
        Ok(())
    });

    // Dedicated tests dispatch the same player-copy event with fresh players.
    ServerPlayerEvents::COPY_FROM.register_local(move |old, replacement, _| {
        if visits.get(old)?.is_none() {
            assert_eq!(
                EntityAttachment::<bool>::register("rustfabric_lifecycle:late", persistent),
                Err(RegistrationError::OutsideInitializer)
            );
            assert!(scores.watch(old)?);
            assert!(!scores.watch(old)?);
            assert!(flags.watch(old)?);
            assert_eq!(visits.set(old, 0)?, None);
            assert_eq!(visits.get(old)?, Some(0));
            assert_eq!(visits.set(old, i32::MIN)?, Some(0));
            assert_eq!(flag.set(old, true)?, None);
            assert_eq!(flag.remove(old)?, Some(true));
            assert_eq!(flag.remove(old)?, None);
            assert_eq!(flag.set(old, false)?, None);
            assert_eq!(flag.get(old)?, Some(false));
            assert_eq!(session.set(old, true)?, None);
            let rows = VISITS.take();
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].uuid, rows[1].uuid);
            assert_eq!((rows[0].before, rows[0].after), (None, Some(0)));
            assert_eq!((rows[1].before, rows[1].after), (Some(0), Some(i32::MIN)));
            let flags_seen = FLAGS.take();
            assert!(flags_seen.iter().all(|row| row.uuid == rows[0].uuid));
            assert_eq!(
                flags_seen
                    .iter()
                    .map(|row| (row.before, row.after))
                    .collect::<Vec<_>>(),
                [
                    (None, Some(true)),
                    (Some(true), None),
                    (None, None),
                    (None, Some(false))
                ]
            );
            assert!(flags.unwatch(old)?);
            assert!(!flags.unwatch(old)?);
        } else if visits.get(old)? == Some(i32::MIN) && session.get(old)? == Some(true) {
            // Java wrote to both objects between callbacks. Only the watched
            // instance and the still-enabled key should have delivered data.
            let rows = VISITS.take();
            assert_eq!(rows.len(), 2);
            assert_eq!((rows[0].before, rows[0].after), (Some(i32::MIN), Some(81)));
            assert_eq!((rows[1].before, rows[1].after), (Some(81), Some(i32::MIN)));
            assert!(FLAGS.take().is_empty());
            assert!(scores.unwatch(old)?);
            assert!(!scores.unwatch(old)?);
            assert!(scores.watch(replacement)?);
            assert!(scores.unwatch(replacement)?);
            assert!(scores.watch(replacement)?);
            assert_eq!(visits.set(replacement, 4)?, None);
            assert_eq!(visits.remove(replacement)?, Some(4));
            let copied = VISITS.take();
            assert_eq!(copied.len(), 2);
            assert_eq!((copied[0].before, copied[0].after), (None, Some(4)));
            assert_eq!((copied[1].before, copied[1].after), (Some(4), None));
            assert!(scores.unwatch(replacement)?);
            assert_eq!(receipt.set(old, rows[1].uuid as i32)?, None);
            assert_eq!(receipt.set(replacement, copied[1].uuid as i32)?, None);
        }
        Ok(())
    });
    PlayerPickItemEvents::ENTITY.register_local(move |player, entity, include| {
        if include && visits.get(player)? == Some(i32::MIN) {
            assert_eq!(visits.set(entity, i32::MAX)?, None);
            assert_eq!(flag.set(entity, false)?, None);
            assert_eq!(session.set(entity, true)?, None);
        }
        Ok(None)
    });
}
