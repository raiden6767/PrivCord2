#![allow(clippy::unwrap_used)]

use privcord_ffi::{BitChatKeyCallbacks, BitChatSession, FfiError};
use std::sync::Arc;

struct Keys(u8);

impl BitChatKeyCallbacks for Keys {
    fn load_bitchat_identity(&self) -> Option<Vec<u8>> {
        let mut material = vec![self.0; 32];
        material.extend([self.0 + 3; 32]);
        Some(material)
    }
}

#[test]
fn session_refuses_an_invalid_separate_identity() {
    assert!(matches!(
        BitChatSession::open("Alice".into(), Arc::new(Keys(0))),
        Err(FfiError::SecureStorage),
    ));
}

#[test]
fn reopening_with_the_same_sealed_material_preserves_the_public_peer_id() {
    use std::time::{SystemTime, UNIX_EPOCH};

    let peer_id = |key| {
        let session = BitChatSession::open("Alice".into(), Arc::new(Keys(key))).unwrap();
        session.set_enabled(true).unwrap();
        session.poll_public_messages().unwrap();
        let packets = session.drain_packets();
        let now = u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        privcord_crypto::bitchat::verify_announcement(packets.first().unwrap(), now)
            .unwrap()
            .id()
    };
    assert_eq!(peer_id(1), peer_id(1));
    assert_ne!(peer_id(1), peer_id(2));
}

#[test]
fn public_sessions_exchange_only_verified_packets_and_clear_on_disable() {
    let a = BitChatSession::open("Alice".into(), Arc::new(Keys(1))).unwrap();
    let b = BitChatSession::open("Bob".into(), Arc::new(Keys(2))).unwrap();
    assert!(a.drain_packets().is_empty());
    assert_eq!(a.send_public_text("disabled".into()), Err(FfiError::Busy));
    assert!(!b.push_packet(vec![1]));
    a.set_enabled(true).unwrap();
    b.set_enabled(true).unwrap();
    a.send_public_text("hello".into()).unwrap();
    let packets = a.drain_packets();
    assert_eq!(packets.len(), 2);
    assert!(!b.push_packet(vec![0; 8192]));
    for wire in packets {
        assert!(b.push_packet(wire.clone()));
        assert!(b.push_packet(wire));
    }
    let received = b.poll_public_messages().unwrap();
    assert_eq!(received.len(), 1);
    assert_eq!(received.first().unwrap().text, "hello");
    assert!(!b.drain_packets().is_empty());
    for _ in 0..64 {
        assert!(b.push_packet(vec![0]));
    }
    assert!(!b.push_packet(vec![0]));
    b.send_public_text("queued on the host".into()).unwrap();
    b.set_enabled(false).unwrap();
    assert!(b.drain_packets().is_empty());
    b.set_enabled(true).unwrap();
    assert!(b.poll_public_messages().unwrap().is_empty());
}

#[test]
fn a_full_outbound_queue_keeps_pending_packets_until_the_host_drains_them() {
    let session = BitChatSession::open("Alice".into(), Arc::new(Keys(1))).unwrap();
    session.set_enabled(true).unwrap();
    for _ in 0..63 {
        session.send_public_text("pending".into()).unwrap();
    }
    assert_eq!(
        session.send_public_text("overflow".into()),
        Err(FfiError::Busy)
    );
    // One announcement and one packet for each accepted send.
    assert_eq!(session.drain_packets().len(), 64);
    session.send_public_text("after drain".into()).unwrap();
    assert_eq!(session.drain_packets().len(), 1);
}
