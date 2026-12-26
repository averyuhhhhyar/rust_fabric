//! Exhaustively interleave two publishers with a concurrent JVM reader.
use loom::{
    sync::{
        Arc,
        atomic::{AtomicI32, AtomicU32, Ordering},
    },
    thread,
};
#[path = "../src/subscriptions.rs"]
mod subscriptions;
use subscriptions::Subscriptions;

fn race(left: i32, right: i32) {
    loom::model(move || {
        let table = Arc::new(Subscriptions {
            words: std::array::from_fn(|_| AtomicU32::new(0)),
            revision: AtomicI32::new(0),
        });
        let publishers = [left, right].map(|id| {
            let table = Arc::clone(&table);
            thread::spawn(move || table.insert(id))
        });
        let revision = table.revision();
        let a = table.word(0).count_ones();
        let b = table.word(1).count_ones();
        assert!(a + b >= revision as u32);
        for worker in publishers {
            worker.join().unwrap();
        }
        assert_eq!(table.revision(), if left == right { 1 } else { 2 });
        for id in [left, right] {
            assert_ne!(0, table.word(id as usize / 32) & (1 << (id % 32)));
        }
    });
}

#[test]
fn duplicate_subscriptions_publish_once() {
    race(31, 31)
}
#[test]
fn same_word_merges_without_overwriting() {
    race(0, 31)
}
#[test]
fn revision_observes_both_words() {
    race(31, 32)
}
