use super::*;

fn basic() -> MobType {
    MobType::new(MobCategory::Creature, |spawn| {
        MobData::new(spawn.entity_id())
    })
}

#[test]
fn registrations_are_private_to_the_initializer_and_rollback_on_failure() {
    let key = MobKey::parse("test:glider").unwrap();
    assert_eq!(
        MobKey::parse("test:/../glider"),
        Err(RegistrationError::InvalidKey)
    );
    assert_eq!(
        register(key, basic()),
        Err(RegistrationError::OutsideInitializer)
    );
    let mut out = [0; 32];
    assert_eq!(
        initialize("test", || {
            assert_eq!(initialize("other", || 0), -2);
            register(key, basic()).unwrap();
            assert!(declared(key));
            assert!(!std::thread::spawn(move || declared(key)).join().unwrap());
            assert_eq!(register(key, basic()), Err(RegistrationError::Duplicate));
            assert_eq!(definitions(&mut out), -1);
            -3
        }),
        -3
    );
    assert!(!declared(key));
    assert_eq!(definitions(&mut out), -1);
}

#[test]
fn invalid_mobs_never_reserve_a_slot() {
    assert_eq!(
        initialize("test", || {
            let key = MobKey::parse("test:x").unwrap();
            assert_eq!(
                register(MobKey::parse("test2:x").unwrap(), basic()),
                Err(RegistrationError::ForeignNamespace)
            );
            for n in [0.0, -1.0, f32::NAN, f32::INFINITY] {
                for mob in [basic().dimensions(n, 1.0), basic().dimensions(1.0, n)] {
                    assert_eq!(
                        register(key, mob),
                        Err(RegistrationError::InvalidDimensions)
                    );
                }
            }
            for mob in [
                basic().tracking(0, 1),
                basic().tracking(i32::MAX, 1),
                basic().tracking(1, 0),
            ] {
                assert_eq!(register(key, mob), Err(RegistrationError::InvalidTracking));
            }
            assert!(!declared(key));
            let name = format!("test:{}", "x".repeat(65507));
            register(MobKey::parse(&name).unwrap(), basic()).unwrap();
            assert_eq!(
                register(key, basic()),
                Err(RegistrationError::DescriptorFull)
            );
            -1
        }),
        -1
    );
}

#[test]
fn transfer_closes_registration_and_keeps_the_full_signed_data_domain() {
    let first = MobKey::parse("a:b").unwrap();
    let second = MobKey::parse("a:c").unwrap();
    assert_eq!(
        initialize("a", || {
            register(
                first,
                basic().dimensions(0.5, 1.0).tracking(7, 4).persistent(),
            )
            .unwrap();
            register(
                second,
                MobType::new(MobCategory::Ambient, |_| MobData::new(-7)),
            )
            .unwrap();
            let egg = super::super::Item::new().spawn_egg(first);
            assert!(egg.validate().is_ok());
            assert_eq!(
                egg.on_use(|_, _, _| unreachable!()).validate(),
                Err(super::super::RegistrationError::IncompatibleSpawnEgg)
            );
            0
        }),
        0
    );
    assert!(!declared(first));
    assert_eq!(
        register(first, basic()),
        Err(RegistrationError::OutsideInitializer)
    );
    let mut bytes = [0; 50];
    assert_eq!(definitions(&mut bytes[..49]), -1);
    assert_eq!(definitions(&mut bytes), 50);
    assert_eq!(definitions(&mut bytes), -1);
    assert_eq!(&bytes[..11], b"RFM1\x00\x03a:b\x01\x01");
    assert_eq!(&bytes[11..15], &0.5_f32.to_be_bytes());
    assert_eq!(&bytes[23..27], &4_i32.to_be_bytes());
    assert_eq!(&bytes[27..34], b"\x00\x03a:c\x02\x00");
    for id in [0, -1, i32::MIN, i32::MAX] {
        let value = create(0, id);
        assert_eq!(value >> 32, 1);
        assert_eq!(value as i32, id);
        assert_eq!(create(1, id) as i32, -7);
    }
    assert_eq!(create(-1, 0), 0);
    assert_eq!(create(2, 0), 0);
}
