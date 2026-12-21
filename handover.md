# PrivCord2 Master PRD handover

## Resume point

- Work in `/workspace/privcord2-merge-all` on the selected Cloud machine. The GitHub repository is `raiden6767/PrivCord2`. Read [AGENTS.md](AGENTS.md) and [CLAUDE.md](CLAUDE.md).
- The user wants verified changes pushed directly to `main`. Batch related changes, preserve Git history, and keep the full Master PRD goal active through release acceptance.
- Use the [Master PRD](docs/MASTER_PRD_000-003.md) and [acceptance status](docs/MASTER_PRD_STATUS.md) to distinguish implementation, automated checks, and release evidence.
- Before the session ends, refresh this handover with the pushed commit, the latest CI result, the build links, and the next concrete task.

## Verified work

- `d232107` includes the unprovisioned Private Network transport policy, Android and Windows update guards, and Android push-wake isolation. Android tests, emulator launch, Windows installer, desktop tests, and fuzzing passed. The Linux audit identified a dependency advisory. [CI](https://github.com/raiden6767/PrivCord2/actions/runs/50774742474)
- `88220dd` upgrades BitChat's X25519 dependency and updates the fuzz lockfile. All three lockfile audits found zero vulnerabilities. Local precheck, all-feature workspace Clippy, and BitChat key and packet tests passed. This revision also passed the Android unit, APK, and emulator checks. [CI](https://github.com/raiden6767/PrivCord2/actions/runs/50806580826)
- `6edd051` gives newly queued group texts a seven-day deadline, with durable per-member receipts and native backup restoration. It retains the message and expires unacknowledged delivery. Start the next delivery slice in [`cancel_queued_send`](crates/privcord-engine/src/core/social.rs) and test that a group cancellation is atomic and respects attempts and partial delivery.
- Android BitChat has a separate sealed signing identity and a bounded Rust packet interface. Private relay server admission and credential-free signed provisioning probes are in place. Ordinary routes stay paused when the private mode has no configured profile.

## Android test build

- The interim APKs are from commit `acf996283065a99b1c841a59f479eabc84fed3e4`. Both signatures and SHA-256 checksums were verified, and CI launched an APK from the same source on an emulator. [Build and APKs](https://github.com/raiden6767/PrivCord2/actions/runs/50773034066)
- Cloud copies are under `/workspace/shared/downloads/PrivCord2-acf9962/`. That directory holds ARM64 and ARMv7 APKs, `SOURCE_COMMIT`, `SHA256SUMS`, and `BUILD_INFO.txt`. GitHub Actions artifacts have a three-day retention period.
- At release acceptance, run the [Android-only workflow](https://github.com/raiden6767/PrivCord2/actions/workflows/test-builds.yml) from the verified `main` commit with `android_only=true` and `publish=false`. Confirm the run head, verify the signatures and manifest, and deliver the APK and its checksum.

## Remaining implementation and acceptance

1. Finish delivery expiry, cancellation, and storage bounds against PRD 002. Exercise partial group receipts, restart and restore, attachment expiry and cleanup, and concurrent staging. Keep user-visible delivery states accurate.
2. Implement profile-scoped state and credentials on Android and desktop. Recheck the signed network ID and pinned relay key before presenting membership credentials, restrict routes to the active profile, and keep public and private outboxes separate across profile changes.
3. Connect the BitChat adapter to Bluetooth GATT, validate official-client traffic, and finish opt-in external Nostr interoperability. See [INTEROPERABILITY.md](docs/INTEROPERABILITY.md).
4. Collect packet captures across restrictive mode transitions, physical-device and official-client results, independent-provider failover measurements, and an independent security review. Record the build and environment for each result. The Cloud checkout has no physical phones, Android SDK, or Windows installation. The emulator and Windows package checks run in GitHub Actions.

## Local verification

Run `scripts/precheck.sh --quick` before each push and run the tests that cover the modified workflow. For host builds on this workspace, use `/workspace/.cargo/bin` on PATH, `CARGO_HOME=/workspace/.cargo`, `RUSTUP_HOME=/workspace/.rustup`, `CARGO_TARGET_DIR=/workspace/PrivCord2/target`, and `CARGO_INCREMENTAL=0`. Check free disk space before compiling additional targets.
