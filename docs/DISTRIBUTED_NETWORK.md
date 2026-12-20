# Distributed network infrastructure

## Phase 0 audit

The baseline is PrivCord2 main at `eeeeed7`, with the original PrivCord source at `213cfa1`. PRD 001 added a protocol adapter boundary. The native engine still carries production messaging. Live BitChat and external Nostr messaging adapters remain pending. PRD 002 work is under review in the offline transport, delivery recovery, outbox capacity and Battery Saver PRs. These PRs are separate from the baseline.

| Dependency | Classification | What works today |
| --- | --- | --- |
| Local native engine and keys | Essential | Rust owns pinned identities, authenticated sessions, delivery receipts and retries. Android and desktop hold identity secrets through platform storage. |
| WebRTC | Replaceable | Direct data channels use ICE. Manual codes can establish a connection without signaling relays. Native LAN and BLE offer local paths on supported devices. |
| Discovery and signaling | Replaceable | Default Nostr relays and configurable PrivCord relays carry sealed signaling. Multiple endpoints can be configured. Contact cards and authenticated LAN discovery support local setup. |
| Legacy Node relay | Redundant | The Rust `privcord-server` serves the native relay protocol. The original implementation survives in history. |
| STUN and TURN | Replaceable | STUN helps discover public addresses. TURN is useful on restrictive networks. Operators can supply PrivCord TURN or a compatible server. |
| Relay mailboxes | Optional | The native server can retain opaque envelopes in bounded persistent storage. The sender's retransmit queue remains local. Existing relays have separate limits and lifetimes. |
| Push wakeups | Platform-imposed for background push, optional for messaging | Android can use UnifiedPush with a compatible distributor. Direct messaging does not require a push provider. Background delivery depends on the platform. |
| Storage | Essential for persistence | Clients use SQLCipher. Server storage uses local files or redb depending on the role and configuration. Managed storage is not required. |
| Public hosting, DNS and TLS | Replaceable | An operator with a reachable host can run the binary or container from the deployment guide. Public endpoints generally need DNS and TLS. Infrastructure cost depends on hosting, disk and egress. No actual operator billing was supplied. |

The server already has a persistent key separate from messaging identities, proof of possession, operator trust roots, vouches, revocation records, authenticated admin access and traffic, disk and connection limits. Access tokens authorize use where configured. A valid server signature identifies the signer. It says nothing about operator trust, network reachability or privacy guarantees. Relays can see traffic metadata and may withhold messages. See [metadata audit](../METADATA_AUDIT.md), [deployment](DEPLOYMENT.md) and [server benchmarks](SERVER_BENCHMARKS.md).

Existing tests cover native routing, relay reconnects, real loopback transport, mailbox storage, quotas, operator trust and TURN. The published benchmarks measure a shared test container. They do not establish hosted cost, independent multi-operator reliability or phone battery consumption.

## Phase 1 signed node capabilities

Use `GET /identity/capabilities?nonce=<hex>` at a configured server. Generate a fresh challenge and verify the response against the server key pinned through an independent trust decision. The version 1 record reports native relay, mailbox, Nostr and TURN support plus whether the native server requires a token. The signature covers every reported flag and the challenge. The endpoint returns no credentials, client identifiers or operator identity. The existing discovery and identity endpoints stay available.

For interoperability, the context passed to the existing scoped server proof is `node-capabilities-v1:R:M:N:T:A`. Each letter is replaced with `0` or `1` for the corresponding field in order: relay, mailbox, nostr, turn and requires_token. The proof uses the existing `privcord-prove-for-v1` signing format with the server public key, context and nonce. Unknown versions, mismatched challenges, unknown fields and mismatched pinned keys fail verification. A mailbox claim requires a native relay.

This endpoint is available on the native server. It does not register the server with a directory or select it in client apps. Client bootstrap discovery, node selection, independent operator failover drills and network isolation still need implementation or verification. To roll back this slice, return to a previous server binary. Key storage, data files and existing endpoints use the same formats.

Operators can check a configured node from the CLI with its separately obtained public key.

```sh
privcord-server inspect-node https://relay.example.org --key "$PINNED_SERVER_KEY"
```

The command reads a response of up to 4 KiB from the supplied endpoint and declines redirects. It exits unsuccessfully for an unreachable node, an invalid response or a mismatch. A successful result is an authenticated inventory, with service health and actual delivery verified separately.

Capability probes use the existing blocked-address policy and a separate bounded request budget. The server tracks at most 1,024 address groups each minute and admits up to 30 probes per group during that window. Over-budget requests receive HTTP 429.
