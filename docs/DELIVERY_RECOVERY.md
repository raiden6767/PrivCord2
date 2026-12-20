# Delivery recovery

When the last authenticated route to a contact drops, PrivCord makes previously sent and unacknowledged text eligible for retry. It saves the updated deadline in the existing outbox, so closing the app between routes preserves the retry. A new route authenticates before sending the original message ID. The receiver deduplicates the message and can send another receipt if the first receipt was lost.

On an uninterrupted link, the first receipt timeout remains 20 seconds. Repeated attempts use waits of approximately 40, 80, and 120 seconds. A deterministic offset of up to 999 milliseconds spreads retries across messages and recipients. Each message retains its own deadline, so new messages can send while an older one awaits acknowledgment. File resume, relay repost schedules, and message deletion retain their existing behavior.

The storage schema and message format are unchanged. Reverting the change restores the fixed text retry interval. The engine repairs outbox deadlines on startup and continues retrying outstanding messages.

Deleting an unsent message already cancels its outbox entry. A regression test checks that the canceled message stays absent when a route returns. This change leaves expiration policy and storage limits for a separate implementation.

Run the targeted regression tests from the repository root.

```sh
cargo test --workspace --locked --test engine --test lifecycle --test simulation
```
