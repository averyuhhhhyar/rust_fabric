use super::*;
use std::sync::Barrier;

fn encoded(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"RFD1".to_vec();
    for (pack, bytes) in entries {
        out.extend((pack.len() as u16).to_be_bytes());
        out.extend(pack.as_bytes());
        out.extend((bytes.len() as u32).to_be_bytes());
        out.extend(*bytes);
    }
    out
}

#[test]
fn stack_order_exact_bytes_and_empty_stack() {
    let bytes = encoded(&[("builtin", &[0, 255]), ("file/主", b"")]);
    let selected = parse(&bytes, |layers| {
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].pack, "builtin");
        assert_eq!(layers[0].bytes, [0, 255]);
        assert_eq!(layers[1].pack, "file/主");
        assert!(layers[1].bytes.is_empty());
        Ok(layers[1].pack.to_owned())
    });
    assert_eq!(selected, Ok(String::from("file/主")));
    assert_eq!(parse(b"RFD1", |layers| Ok(layers.len())), Ok(0));
}

#[test]
fn refuse_partial_or_oversized_input_before_decoder() {
    let one = encoded(&[("file/a", b"xyz")]);
    let refused = |bytes: &[u8]| {
        parse(bytes, |_| -> std::result::Result<(), String> {
            panic!("decoder was called")
        })
    };
    for i in 0..one.len() {
        if i != 4 {
            assert_eq!(refused(&one[..i]), Err(DataError::Malformed));
        }
    }
    assert_eq!(refused(&[1]), Err(DataError::Read));
    assert_eq!(refused(&[2]), Err(DataError::Limit));
    assert_eq!(refused(&encoded(&[("", b"")])), Err(DataError::Malformed));
    assert_eq!(
        refused(&encoded(&[(&"p".repeat(1025), b"x")])),
        Err(DataError::Limit)
    );
    let mut invalid = one;
    invalid[6] = 0xff;
    assert_eq!(refused(&invalid), Err(DataError::Malformed));
    let mut exact = encoded(&[("p", &vec![7; (1 << 20) - 11])]);
    assert_eq!(
        parse(&exact, |layers| Ok(layers[0].bytes.len())),
        Ok((1 << 20) - 11)
    );
    exact.push(0);
    assert_eq!(refused(&exact), Err(DataError::Limit));
    let many = vec![("p", b"x".as_slice()); 65];
    assert_eq!(
        parse(&encoded(&many[..64]), |layers| Ok(layers.len())),
        Ok(64)
    );
    assert_eq!(refused(&encoded(&many)), Err(DataError::Limit));
}

#[test]
fn failed_reload_keeps_last_publication_and_recovers() -> Result<()> {
    let data = ServerData::<usize>::new();
    let empty = || Ok(b"RFD1".to_vec());
    data.begin();
    data.attempt(false, || panic!(), |_| panic!())?;
    let absent = data.current().unwrap();
    assert_eq!(absent.error, Some(DataError::ReloadFailed));
    assert!(absent.value.is_none());
    data.attempt(true, empty, |_| Ok(3))?;
    let old = data.current().unwrap();
    let unchanged = |cause| {
        let current = data.current().unwrap();
        assert_eq!(current.error, Some(cause));
        assert!(Arc::ptr_eq(
            old.value.as_ref().unwrap(),
            current.value.as_ref().unwrap()
        ));
        assert_eq!(current.revision, 1);
    };
    data.attempt(false, || panic!(), |_| panic!())?;
    unchanged(DataError::ReloadFailed);
    data.attempt(true, || Ok(vec![1]), |_| panic!())?;
    unchanged(DataError::Read);
    let failed = data.attempt(
        true,
        || Err(jni::errors::Error::WrongObjectType),
        |_| panic!(),
    );
    assert!(failed.is_err());
    unchanged(DataError::Read);
    data.attempt(true, empty, |_| Err("invalid".to_owned()))?;
    unchanged(DataError::Rejected("invalid".to_owned()));
    data.attempt(true, empty, |_| panic!("bad decoder"))?;
    unchanged(DataError::Panicked);
    data.attempt(true, empty, |_| Ok(6))?;
    let new = data.current().unwrap();
    assert_eq!(new.revision, 2);
    assert!(new.error.is_none());
    assert_eq!(new.value.as_deref(), Some(&6));
    assert_eq!(old.value.as_deref(), Some(&3));
    Ok(())
}

#[test]
fn nested_load_and_stale_world_cannot_replace_new_owner() -> Result<()> {
    let data = ServerData::new();
    data.begin();
    let before = data.current().unwrap();
    data.attempt(
        true,
        || Ok(b"RFD1".to_vec()),
        |_| {
            assert!(Arc::ptr_eq(&data.current().unwrap(), &before));
            data.publish(before.clone(), Ok(3));
            Ok(7)
        },
    )?;
    assert_eq!(data.current().unwrap().value.as_deref(), Some(&3));
    data.end();
    assert!(data.current().is_none());
    data.begin();
    data.publish(before, Ok(11));
    assert!(data.current().unwrap().value.is_none());
    data.end();
    Ok(())
}

#[test]
fn concurrent_servers_keep_separate_data() {
    let data = ServerData::new();
    let barrier = Barrier::new(3);
    thread::scope(|scope| {
        for id in [4, 11] {
            let barrier = &barrier;
            let handle = data.clone();
            scope.spawn(move || {
                handle.begin();
                handle.publish(handle.current().unwrap(), Ok(id));
                barrier.wait();
                let value = handle.current().unwrap();
                barrier.wait();
                handle.end();
                assert_eq!(value.value.as_deref(), Some(&id));
                assert!(handle.current().is_none());
            });
        }
        barrier.wait();
        assert!(data.current().is_none());
        barrier.wait();
    });
    assert!(data.0.lock().unwrap().is_empty());
}
