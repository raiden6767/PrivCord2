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

The native server exposes this endpoint for operator inspection and configured clients. Client bootstrap discovery, node selection, independent operator failover drills and network isolation still need implementation or verification. Key storage, data files and existing endpoints use the same formats.

Operators can check a configured node from the CLI with its separately obtained public key.

```sh
privcord-server inspect-node https://relay.example.org --key "$PINNED_SERVER_KEY"
```

The command reads a response of up to 4 KiB from the supplied endpoint and declines redirects. It exits unsuccessfully for an unreachable node, an invalid response or a mismatch. A successful result is an authenticated inventory, with service health and actual delivery verified separately.

Capability probes use the existing blocked-address policy and a separate bounded request budget. The server tracks at most 1,024 address groups each minute and admits up to 30 probes per group during that window. Over-budget requests receive HTTP 429.

## Verified discovery in the apps

The saved-server flow reads the capability version advertised by the node, proves the server key using the existing pin, then verifies a fresh capability response before sending a token or accepting its native relay and TURN roles. A verified TURN role uses the existing same-origin `/turn` endpoint. Servers that predate capability proofs retain the existing identity-only discovery path. The apps save a requirement for signed capabilities once a proof is verified, so a later refresh or restart cannot fall back to unsigned roles for that server. A first connection still relies on the existing first-use identity and HTTPS policy.

If proof validation fails, the server is removed from effective routing while other configured sources remain eligible. Protocol compatibility with an older server is independent of the operator's trust in that server. Automatic public bootstrap discovery and independent-provider outage drills remain pending.

Keep capability support enabled when rolling back a deployment used by clients that already require signed proofs. An older server binary can still read the same data files, but those clients will remove that server from effective routing until it can prove its capabilities again.

The desktop native signaling integration test exercises a controlled relay shutdown. It runs two real PrivCord server instances on loopback with separate storage, confirms delivery through both, shuts down one, and verifies that a new sealed message reaches a recipient using the remaining relay. Both app hosts have both routes configured before the shutdown. The test models a single infrastructure failure on one machine.

The apps check up to four configured server origins independently. Each completed check updates routing immediately, including when a different origin is still waiting on DNS or a timeout. Desktop refreshes its configured sources when the browser comes back online. Android retries failed discovery when the default network changes or regains internet validation.

## Self-hosted relay shutdown and restart

Unix service managers can stop `privcord-server serve` with SIGTERM. The server follows the same shutdown path as Ctrl+C and closes its relay storage before the process exits.

A Linux x86-64 smoke test ran two separate server processes with loopback listeners and separate data directories. It used a debug build in a container with a four-CPU quota, with mailbox storage enabled and Nostr, TURN and administration disabled. The operator CLI verified each node with its own pin and rejected the first node's pin at the second. After the first process exited successfully on SIGTERM, the second still verified. The restarted process verified with its original pin.

In that single run the initial health checks passed after 47 ms and 45 ms, and the restarted process passed after 22 ms. Resident memory sampled after the probes was about 22.6 MiB and 22.1 MiB per process. These are loopback, low-load measurements. Hosted costs, public network availability and long-duration behavior require separate measurements.
