//! Exercise server-owned data without retaining player or entity references.
use fabric::{
    content::{AttachmentOptions, EntityAttachment, RegistrationError},
    event::{PlayerPickItemEvents, ServerPlayerEvents},
};

pub fn register() {
    let persistent = AttachmentOptions::new().persistent();
    let visits = EntityAttachment::<i32>::register(
        "rustfabric_lifecycle:visits",
        persistent.copy_on_death(),
    )
    .unwrap();
    let flag = EntityAttachment::<bool>::register("rustfabric_lifecycle:flag", persistent).unwrap();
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
    ServerPlayerEvents::COPY_FROM.register_local(move |old, _, _| {
        if visits.get(old)?.is_none() {
            assert_eq!(
                EntityAttachment::<bool>::register("rustfabric_lifecycle:late", persistent),
                Err(RegistrationError::OutsideInitializer)
            );
            assert_eq!(visits.set(old, 0)?, None);
            assert_eq!(visits.get(old)?, Some(0));
            assert_eq!(visits.set(old, i32::MIN)?, Some(0));
            assert_eq!(flag.set(old, true)?, None);
            assert_eq!(flag.remove(old)?, Some(true));
            assert_eq!(flag.remove(old)?, None);
            assert_eq!(flag.set(old, false)?, None);
            assert_eq!(flag.get(old)?, Some(false));
            assert_eq!(session.set(old, true)?, None);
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
