use super::{Item, ItemKey, Rarity, RegistrationError as Error, phase};

#[test]
fn behavior_slots_skip_default_items_and_keep_registration_order() {
    use crate::minecraft::InteractionResult;
    assert!(super::CreativeTab::parse("invalid").is_err());
    assert_eq!(
        phase::initialize("mod", || {
            phase::register(key("mod:a"), Item::new).unwrap();
            phase::register(key("mod:b"), || Item {
                use_item: Some(|_, _, _| Ok(InteractionResult::Pass)),
                tab: Some(super::CreativeTab::parse("other:gems").unwrap()),
                ..Item::new()
            })
            .unwrap();
            1
        }),
        1
    );
    assert_eq!(
        take(),
        b"RFI1\0\x05mod:a\0\0\0\0\0\0\0\x05mod:b\0\0\0\0\0\x30\0\x0aother:gems"
    );
    fabric_bindings::if_content_item_use! {
        assert!(phase::handler(-1).is_none());
        assert!(phase::handler(0).is_some());
        assert!(phase::handler(1).is_none());
    }
}

fn key(name: &str) -> ItemKey<'_> {
    ItemKey::parse(name).unwrap()
}

fn take() -> Vec<u8> {
    let mut buffer = vec![0; 65536];
    let len = usize::try_from(phase::take(&mut buffer)).unwrap();
    buffer.truncate(len);
    assert_eq!(phase::take(&mut buffer), -1);
    buffer
}

#[test]
fn identifiers_are_explicit_and_asset_safe() {
    for name in [
        "",
        "a",
        ":tool",
        "tools:",
        "tools:UP",
        "a:b:c",
        "a:x y",
        "a:à",
        "mod:/ruby",
        "mod:../ruby",
        "mod:a//ruby",
        "mod:ruby/",
        "mod:test/./x",
    ] {
        assert_eq!(ItemKey::parse(name), Err(Error::InvalidKey), "{name}");
    }
    let name = "my_mod-1:gem/blue.2";
    assert_eq!(key(name).as_str(), name);
}

#[test]
fn initializer_order_default_properties_and_single_delivery() {
    assert_eq!(
        phase::initialize("mod", || {
            phase::register(key("mod:z"), Item::new).unwrap();
            phase::register(key("mod:a"), || {
                Item::new()
                    .stacks_to(16)
                    .rarity(Rarity::Rare)
                    .fire_resistant()
            })
            .unwrap();
            phase::register(key("mod:b"), || Item::new().durability(300)).unwrap();
            assert_eq!(phase::take(&mut [0; 64]), -1);
            7
        }),
        7
    );
    assert_eq!(phase::take(&mut [0; 4]), -1);
    assert_eq!(
        take(),
        b"RFI1\0\x05mod:z\0\0\0\0\0\0\0\x05mod:a\x10\0\0\0\0\x0B\0\x05mod:b\0\0\0\x01\x2C\0"
    );
}

#[test]
fn only_the_current_common_thread_can_queue_items() {
    let item = key("mod:gem");
    assert_eq!(
        phase::register(item, Item::new),
        Err(Error::OutsideInitializer)
    );
    assert_eq!(
        phase::initialize("mod", || {
            let other = std::thread::spawn(move || phase::register(item, Item::new));
            assert_eq!(other.join().unwrap(), Err(Error::OutsideInitializer));
            assert_eq!(phase::initialize("nested", || panic!()), -2);
            assert_eq!(
                phase::register(key("other:gem"), || panic!()),
                Err(Error::ForeignNamespace)
            );
            phase::register(item, Item::new).unwrap();
            assert_eq!(phase::register(item, || panic!()), Err(Error::Duplicate));
            -2
        }),
        -2
    );
    assert_eq!(phase::take(&mut [0; 64]), -1);
    assert_eq!(phase::initialize("mod", || 0), 0);
    assert_eq!(
        phase::register(item, Item::new),
        Err(Error::OutsideInitializer)
    );
    assert_eq!(take(), b"RFI1");
}

#[test]
fn invalid_settings_leave_the_key_available() {
    let item = key("mod:gem");
    assert_eq!(
        phase::initialize("mod", || {
            for (settings, expected) in [
                (Item::new().stacks_to(0), Error::InvalidStackSize),
                (Item::new().stacks_to(100), Error::InvalidStackSize),
                (Item::new().durability(0), Error::InvalidDurability),
                (Item::new().durability(-1), Error::InvalidDurability),
                (
                    Item::new().stacks_to(2).durability(7),
                    Error::StackableDamageable,
                ),
                (
                    Item::new().durability(7).stacks_to(2),
                    Error::StackableDamageable,
                ),
            ] {
                assert_eq!(phase::register(item, || settings), Err(expected));
            }
            phase::register(item, || Item::new().durability(1).stacks_to(1)).unwrap();
            phase::register(key("mod:max"), || Item::new().stacks_to(99)).unwrap();
            0
        }),
        0
    );
    assert_eq!(take().len(), 34);
}

#[test]
fn a_factory_can_register_an_item_without_borrowing_the_queue() {
    let item = key("mod:gem");
    assert_eq!(
        phase::initialize("mod", || {
            assert_eq!(
                phase::register(item, || {
                    phase::register(item, Item::new).unwrap();
                    Item::new().stacks_to(2)
                }),
                Err(Error::Duplicate)
            );
            0
        }),
        0
    );
    assert_eq!(take().len(), 19);
}

#[test]
fn exact_byte_limit_is_accepted_without_truncation() {
    assert_eq!(
        phase::initialize("mod", || {
            let name = format!("mod:{}", "x".repeat(65536 - 4 - 8 - 4));
            assert_eq!(
                phase::register(key(&format!("{name}x")), Item::new),
                Err(Error::DescriptorFull)
            );
            phase::register(key(&name), Item::new).unwrap();
            assert_eq!(
                phase::register(key("mod:x"), Item::new),
                Err(Error::DescriptorFull)
            );
            0
        }),
        0
    );
    assert_eq!(take().len(), 65536);
}

#[test]
fn eating_settings_have_a_bounded_descriptor_and_do_not_take_a_callback_slot() {
    use super::Food;
    assert_eq!(
        phase::initialize("mod", || {
            phase::register(key("mod:a"), || Item::new().food(Food::new(0, 0.0))).unwrap();
            phase::register(key("mod:b"), || {
                Item::new()
                    .food(Food::new(6, 0.5).always_edible().consume_ticks(300))
                    .stacks_to(99)
            })
            .unwrap();
            phase::register(key("mod:c"), Item::new).unwrap();
            0
        }),
        0
    );
    assert_eq!(take(), b"RFI1\0\x05mod:a\x80\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x05mod:b\xe3\0\0\0\0\0\x06\x01\x3f\0\0\0\x01\x2c\0\x05mod:c\0\0\0\0\0\0");
}

#[test]
fn invalid_food_never_consumes_the_key_or_budget() {
    use super::Food;
    assert_eq!(
        phase::initialize("mod", || {
            let k = key("mod:a");
            let food = Food::new(4, 0.3);
            for value in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -0.1, f32::MAX] {
                assert_eq!(
                    phase::register(k, || Item::new().food(Food::new(4, value))),
                    Err(Error::InvalidSaturation)
                );
            }
            assert_eq!(
                phase::register(k, || Item::new().food(food.consume_ticks(0))),
                Err(Error::InvalidEatingDuration)
            );
            for item in [
                Item::new().durability(2),
                Item::new().on_use(|_, _, _| Ok(crate::minecraft::InteractionResult::Pass)),
                Item {
                    block_item: true,
                    ..Item::new()
                },
                Item::new().spawn_egg(super::mob::MobKey::parse("mod:mob").unwrap()),
            ] {
                assert_eq!(
                    phase::register(k, || item.food(food)),
                    Err(Error::IncompatibleFood)
                );
            }
            let last = format!("mod:{}", "x".repeat(65536 - 4 - 8 - 4));
            assert_eq!(
                phase::register(key(&last), || Item::new().food(food)),
                Err(Error::DescriptorFull)
            );
            phase::register(key(&last), Item::new).unwrap();
            0
        }),
        0
    );
    assert_eq!(take().len(), 65536);
}
