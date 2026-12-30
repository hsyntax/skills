use relay::{Relay, Status, pump};

#[test]
fn forwards_packets_in_order_around_a_heartbeat() {
    let mut stream = &[0, 2, 128, 127, 255, 0, 0, 0, 0, 1, 9, 9][..];
    let mut bytes = Vec::new();
    let status = pump(&mut Relay::default(), &mut stream, &mut bytes).unwrap();
    assert_eq!(status, Status::Complete(3));
    assert_eq!(bytes, [128, 127, 9]);
    assert!(stream.is_empty());
}
