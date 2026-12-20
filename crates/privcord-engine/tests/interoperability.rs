#![allow(clippy::unwrap_used)]

use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Arc,
    },
};

use privcord_domain::interoperability::{
    Capability, Content, Destination, Encryption, InteroperableMessage, Protocol,
    ProtocolConversation, ProtocolIdentity,
};
use privcord_domain::{ConversationId, MessageId};
use privcord_engine::interoperability::{Adapter, AdapterError, AdapterState, ProtocolManager};

#[derive(Default)]
struct Calls {
    starts: AtomicUsize,
    stops: AtomicUsize,
    sends: AtomicUsize,
}

struct TestAdapter {
    protocol: Protocol,
    calls: Arc<Calls>,
    fail_start: bool,
    incoming: Vec<InteroperableMessage>,
}

impl Adapter for TestAdapter {
    fn protocol(&self) -> Protocol {
        self.protocol
    }

    fn state(&self) -> AdapterState {
        AdapterState::Ready
    }

    fn start(&mut self) -> Result<(), AdapterError> {
        self.calls.starts.fetch_add(1, Relaxed);
        if self.fail_start {
            Err(AdapterError::Unavailable)
        } else {
            Ok(())
        }
    }

    fn stop(&mut self) {
        self.calls.stops.fetch_add(1, Relaxed);
    }

    fn discover(&mut self) -> Result<Vec<ProtocolIdentity>, AdapterError> {
        Ok(vec![ProtocolIdentity {
            protocol: self.protocol,
            address: "peer".into(),
        }])
    }

    fn capabilities(&self, _: &Destination) -> HashSet<Capability> {
        HashSet::from([Capability::PublicText])
    }

    fn send_text(&mut self, _: &Destination, _: &str, _: Encryption) -> Result<(), AdapterError> {
        self.calls.sends.fetch_add(1, Relaxed);
        Ok(())
    }

    fn receive(&mut self) -> Result<Vec<InteroperableMessage>, AdapterError> {
        Ok(std::mem::take(&mut self.incoming))
    }
}

fn register(manager: &mut ProtocolManager, protocol: Protocol, fail_start: bool) -> Arc<Calls> {
    let calls = Arc::new(Calls::default());
    manager
        .register(Box::new(TestAdapter {
            protocol,
            calls: Arc::clone(&calls),
            fail_start,
            incoming: Vec::new(),
        }))
        .unwrap();
    calls
}

#[test]
fn adapters_start_disabled_and_shutdown_is_independent() {
    let mut manager = ProtocolManager::default();
    let mesh = register(&mut manager, Protocol::BitChatMesh, false);
    let nostr = register(&mut manager, Protocol::Nostr, true);

    assert_eq!(
        manager.discover(Protocol::BitChatMesh),
        Err(AdapterError::Disabled)
    );
    manager.set_enabled(Protocol::BitChatMesh, true).unwrap();
    manager.set_enabled(Protocol::BitChatMesh, true).unwrap();
    assert_eq!(mesh.starts.load(Relaxed), 1);

    assert_eq!(
        manager.set_enabled(Protocol::Nostr, true),
        Err(AdapterError::Unavailable)
    );
    assert_eq!(nostr.stops.load(Relaxed), 1);
    assert_eq!(manager.state(Protocol::Nostr), Ok(AdapterState::Disabled));
    assert_eq!(manager.discover(Protocol::BitChatMesh).unwrap().len(), 1);

    manager.set_enabled(Protocol::BitChatMesh, false).unwrap();
    assert_eq!(
        manager.discover(Protocol::BitChatMesh),
        Err(AdapterError::Disabled)
    );
    drop(manager);
    assert_eq!(mesh.stops.load(Relaxed), 1);
}

#[test]
fn public_send_requires_explicit_protection_and_never_falls_back() {
    let mut manager = ProtocolManager::default();
    let mesh = register(&mut manager, Protocol::BitChatMesh, false);
    let nostr = register(&mut manager, Protocol::Nostr, false);
    manager.set_enabled(Protocol::BitChatMesh, true).unwrap();
    manager.set_enabled(Protocol::Nostr, true).unwrap();

    let room = Destination::PublicRoom {
        protocol: Protocol::BitChatMesh,
        address: "nearby".into(),
    };
    let peer = Destination::Peer(ProtocolIdentity {
        protocol: Protocol::BitChatMesh,
        address: "peer".into(),
    });
    let client_support = HashSet::from([Capability::PublicText, Capability::Files]);
    assert_eq!(
        manager.capabilities(&room, &client_support).unwrap(),
        HashSet::from([Capability::PublicText])
    );
    assert_eq!(
        manager.send_text(&room, "public", Encryption::EndToEnd),
        Err(AdapterError::ProtectionUnavailable)
    );
    assert_eq!(
        manager.send_text(&peer, "private", Encryption::EndToEnd),
        Err(AdapterError::Unsupported)
    );
    assert_eq!(
        manager.send_text(&peer, "private", Encryption::Public),
        Err(AdapterError::ProtectionUnavailable)
    );
    assert_eq!(mesh.sends.load(Relaxed), 0);

    manager
        .send_text(&room, "hello", Encryption::Public)
        .unwrap();
    assert_eq!(mesh.sends.load(Relaxed), 1);
    assert_eq!(nostr.sends.load(Relaxed), 0);
    drop(manager);
    assert_eq!(mesh.stops.load(Relaxed), 1);
    assert_eq!(nostr.stops.load(Relaxed), 1);
}

#[test]
fn only_matching_protocol_and_protection_can_enter_the_inbox() {
    let mesh = Protocol::BitChatMesh;
    let public = InteroperableMessage {
        id: MessageId::new("mesh-1").unwrap(),
        external_id: None,
        sender: ProtocolIdentity {
            protocol: mesh,
            address: "peer".into(),
        },
        destination: Destination::PublicRoom {
            protocol: mesh,
            address: "nearby".into(),
        },
        conversation: ProtocolConversation {
            protocol: mesh,
            id: ConversationId::Channel("nearby".into()),
        },
        content: Content::Text("hello".into()),
        sent_at_ms: None,
        received_at_ms: Some(12),
        delivery: None,
        encryption: Some(Encryption::Public),
        transport: None,
        expires_at_ms: None,
        metadata: None,
    };
    let cross_protocol = InteroperableMessage {
        conversation: ProtocolConversation {
            protocol: Protocol::PrivCord,
            ..public.conversation.clone()
        },
        ..public.clone()
    };
    let private_in_clear = InteroperableMessage {
        destination: Destination::Peer(ProtocolIdentity {
            protocol: mesh,
            address: "self".into(),
        }),
        ..public.clone()
    };
    let unknown_protection = InteroperableMessage {
        encryption: None,
        ..public.clone()
    };
    let mut manager = ProtocolManager::default();
    manager
        .register(Box::new(TestAdapter {
            protocol: mesh,
            calls: Arc::new(Calls::default()),
            fail_start: false,
            incoming: vec![
                cross_protocol,
                private_in_clear,
                unknown_protection,
                public.clone(),
            ],
        }))
        .unwrap();
    manager.set_enabled(mesh, true).unwrap();
    assert_eq!(manager.receive(mesh), Ok(vec![public]));
}
