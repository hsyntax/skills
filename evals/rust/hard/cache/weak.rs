use cache::{Event, Op};

#[test]
fn a_hit_protects_the_recent_key() {
    let put = |at, key| Event {
        at,
        key,
        op: Op::Put {
            value: key + 1,
            cost: 1,
            expires_at: 20,
        },
    };
    let read = |at, key| Event {
        at,
        key,
        op: Op::Read,
    };
    let trace = [
        put(1, 1),
        put(2, 2),
        read(3, 1),
        put(4, 3),
        read(5, 2),
        read(6, 1),
        read(7, 3),
    ];
    assert_eq!(cache::replay(2, &trace), [Some(2), None, Some(2), Some(4)]);
}
