# PrivCord2 Master PRD handover

## Resume point

- Work in `/workspace/privcord2-merge-all` on the selected Cloud machine. The GitHub repository is `raiden6767/PrivCord2`. Read [AGENTS.md](AGENTS.md) and [CLAUDE.md](CLAUDE.md).
- The user wants verified changes pushed directly to `main`. Batch related changes, preserve Git history, and keep the full Master PRD goal active through release acceptance.
- Use the [Master PRD](docs/MASTER_PRD_000-003.md) and [acceptance status](docs/MASTER_PRD_STATUS.md) to distinguish implementation, automated checks, and release evidence.
- Before the session ends, refresh this handover with the pushed commit, the latest CI result, the build links, and the next concrete task.

## Verified work

- `d232107` includes the unprovisioned Private Network transport policy, Android and Windows update guards, and Android push-wake isolation. Android tests, emulator launch, Windows installer, desktop tests, and fuzzing passed. The Linux audit identified a dependency advisory. [CI](https://github.com/raiden6767/PrivCord2/actions/runs/50774742474)
- `88220dd` upgrades BitChat's X25519 dependency and updates the fuzz lockfile. All three lockfile audits found zero vulnerabilities. Local precheck, all-feature workspace Clippy, and BitChat key and packet tests passed. This revision also passed the Android unit, APK, and emulator checks. [CI](https://github.com/raiden6767/PrivCord2/actions/runs/50806580826)
- `6edd051` gives newly queued group texts a seven-day deadline, with durable per-member receipts and native backup restoration. This revision passed the Android unit, APK and emulator checks and the hosted desktop end-to-end suite. [CI](https://github.com/raiden6767/PrivCord2/actions/runs/50808308093)
- `fdef628` enables queued group-text cancellation on Android and desktop. Storage schema 7 records whether dispatch has begun. Direct, relay and group forwarding paths close cancellation before handing off the payload. This change covers atomic removal, restart, partial delivery and legacy storage migration. GitHub passed the Android unit and APK, emulator, and Windows installer checks. [CI](https://github.com/raiden6767/PrivCord2/actions/runs/50809936888)
- `48dcf8e` gives new direct and group file sends a durable seven-day deadline. Expiry stops active streams, releases pending delivery entries, and retains the sender's attachment and existing receipts. The local precheck, 39 engine tests, 28 file tests and GitHub CI passed. [CI](https://github.com/raiden6767/PrivCord2/actions/runs/50811866295)
- `c7dcba0` adds **Stop sending file** for active or queued outgoing files on Android and desktop. The engine atomically retires local delivery entries and pauses, clears stream state, and keeps the attachment and existing receipts. The two focused Rust regressions and 21 desktop menu and contract tests passed after restoring the Cloud workspace.
- `3056159` enforces a single 8 GiB attachment budget in SQLite across committed files and declared partial sizes. The storage suite checked concurrent writers on separate connections, rejection without partial message writes, reopening, and release after cleanup. The same commit moves the existing storage test module to satisfy the newer Clippy lint that stopped the [file-cancellation CI run](https://github.com/raiden6767/PrivCord2/actions/runs/51878158243).
- `4863c90` adds durable **Expired** and **Stopped** statuses for timed-out texts and files and stopped file sends. SQLite schema 8 preserves existing outbox entries, attachments and reactions. Local checks passed 39 engine, 30 file, 15 group, 21 SQLite, 173 protocol and 338 desktop tests. One file timing test, seven protocol tests and five desktop tests were skipped.
- The landing page builds locally. GitHub Pages returned HTTP 404 during configuration on the [landing-page workflow](https://github.com/raiden6767/PrivCord2/actions/runs/51878733883). Pages deployment requires repository setup.
- `38e150b` adds signed compressed public-packet receive support for BitChat. Six codec, four FFI and four engine interoperability tests passed locally. The fixtures cover raw DEFLATE, zlib, exact decoded sizes, malformed streams and signature verification. Workspace Clippy and precheck passed. The three lockfiles passed vulnerability scans with advisory warnings.
- `d9514ed` adds bounded BitChat BLE frame assembly. Seven FFI tests passed, including split and coalesced values, isolation across links, invalid lengths and queue backpressure. Kotlin bindings were regenerated and focused Clippy passed. The previous [codec revision's CI](https://github.com/raiden6767/PrivCord2/actions/runs/51880601391) passed Android unit tests, emulator launch, TypeScript build and hosted desktop checks.
- Android BitChat has a separate sealed signing identity and a bounded Rust packet interface. Its per-link BLE stream can assemble split and coalesced characteristic values before signature verification. Private relay server admission and credential-free signed provisioning probes are in place. Ordinary routes stay paused when the private mode has no configured profile.

- `ac29157` enables the explicit foreground Nearby BitChat room on Android. All eight CI jobs passed, including Android unit tests and APK build, emulator launch, Windows installer, and hosted desktop. [Source CI](https://github.com/raiden6767/PrivCord2/actions/runs/51881885987)

## Android test build

- The signed v0.1.3 test APKs use application ID `com.duochat.app.privcord2` and source commit `ac29157d6a06f7ef271bd6dead6c2c21285cfb10`. Both v2 signatures, manifest IDs, embedded Rust libraries, and SHA-256 checksums were verified. These APKs use the repository test certificate. [APK artifact](https://github.com/raiden6767/PrivCord2/actions/runs/51881892176/artifacts/17886690611) · [Source CI](https://github.com/raiden6767/PrivCord2/actions/runs/51881885987)
- Cloud copies are under `/workspace/shared/downloads/PrivCord2-ac29157/` with `SOURCE_COMMIT`, `SHA256SUMS`, and manifest and signature reports. The GitHub artifact has a three-day retention period.
- ARM64 SHA-256 `a01dce7b10576f4ba18ff0a8071d1bc79068a9da141689d322c7180c8ef8b43d`.
- ARMv7 SHA-256 `fdb98136ecdb2ee35b8953220e4d1f05c3e48c54177096279e1ef24cc289f26a`.
- At release acceptance, run the [Android-only workflow](https://github.com/raiden6767/PrivCord2/actions/workflows/test-builds.yml) from the verified `main` commit with `android_only=true` and `publish=false`. Confirm the run head, verify the signatures and manifest, and deliver the APK and its checksum.

## Cross-platform test release

- Test tag `test-ac29157` points to the fully green Android and Windows source revision. The Windows x64 installer is available in its [CI artifact](https://github.com/raiden6767/PrivCord2/actions/runs/51881885987/artifacts/17887096104). Linux desktop and four server builds were dispatched for that tag. [Linux](https://github.com/raiden6767/PrivCord2/actions/runs/51912831184) · [Server](https://github.com/raiden6767/PrivCord2/actions/runs/51912833862)
- The workspace credential returned HTTP 401 at the GitHub release asset upload endpoint, and the failed create left no visible release. The repository-scoped **Publish test prerelease** workflow can publish the tagged bundles after the build runs are successful. Use CI `51881885987`, Android `51881892176`, Linux `51912831184`, and server `51912833862`.

## Remaining implementation and acceptance

1. Verify the experimental Android BitChat GATT room on hardware. Open **Public channels → Nearby BitChat**, join with Bluetooth enabled, and follow the official-client test directions in [INTEROPERABILITY.md](docs/INTEROPERABILITY.md). The host sends whole GATT values and supplies a fresh stream ID on each connection. Android already has a separate native mesh radio in `AndroidMeshRadio.kt`. The official Android release uses a single write-and-notify characteristic and optional peer ID in scan response service data. Apple v2.2.3 assembles raw packet streams across BLE notifications. Verify both this stream and type 0x20 fragmented packets. Keep native mesh framing separate. Verify public traffic with official clients before enabling it broadly. Then finish private sessions, bounded mesh and external Nostr interoperability. See [INTEROPERABILITY.md](docs/INTEROPERABILITY.md).
2. Implement profile-scoped state and credentials on Android and desktop. Recheck the signed network ID and pinned relay key before presenting membership credentials. Restrict routes to the active profile and keep public and private outboxes separate. Android's engine startup currently uses the `main` Keystore slot and `privcord.db`. Desktop's `engine_host.rs` selects `engine.db` and the credential-store entries.
3. Measure concurrent staged transfers and cleanup on physical hardware. Expiry and file stop currently describe the local outbox. Linked devices share recipient receipts and have their own outbound state.
4. Collect packet captures across restrictive mode transitions, physical-device and official-client results, independent-provider failover measurements, and an independent security review. Record the build and environment for each result. The Cloud checkout has no physical phones, Android SDK, or Windows installation. The emulator and Windows package checks run in GitHub Actions.

5. After the Master PRD interoperability work, integrate Matrix with an established SDK and test message exchange with an official client and an authorized homeserver. Keep Matrix identities and connectivity separate from PrivCord private profiles. Scope further app integrations with the user.

## Local verification

Run `scripts/precheck.sh --quick` before each push and run the tests that cover the modified workflow. For host builds on this workspace, use `/workspace/.cargo/bin` on PATH, `CARGO_HOME=/workspace/.cargo`, `RUSTUP_HOME=/workspace/.rustup`, `CARGO_TARGET_DIR=/workspace/PrivCord2/target`, and `CARGO_INCREMENTAL=0`. Check free disk space before compiling additional targets.
