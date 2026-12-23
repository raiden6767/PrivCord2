# Delivery recovery

When the last authenticated route to a contact drops, PrivCord makes previously sent and unacknowledged text eligible for retry. It saves the updated deadline in the existing outbox, so closing the app between routes preserves the retry. A new route authenticates before sending the original message ID. The receiver deduplicates the message and can send another receipt if the first receipt was lost.

On an uninterrupted link, the first receipt timeout remains 20 seconds. Repeated attempts use waits of approximately 40, 80, and 120 seconds. A deterministic offset of up to 999 milliseconds spreads retries across messages and recipients. Each message retains its own deadline, so new messages can send while an older one awaits acknowledgment. Until expiry, file transfers can still resume from saved progress.

The storage schema and message format are unchanged. Reverting the change restores the fixed text retry interval. The engine repairs outbox deadlines on startup and continues retrying outstanding messages.

New direct and group texts and files have a seven-day retry deadline that survives restart and native backup and restore. Group recipients share the same deadline. At expiry, the engine removes unacknowledged deliveries, retains the message, any attachment, and any receipts, and marks the message as failed. A manual retry starts a new seven-day window. The engine limits admission to 4,096 pending recipient deliveries.

The message menu can cancel a queued direct text, a new group text, or a newly queued direct or group file created by the account-key holder before the first dispatch attempt. Cancellation removes the local message, stored attachment, and all of its recipient entries in one transaction. The engine saves the start of dispatch before sending over a direct link, relay, or group member, so restarting cannot reopen cancellation. The storage update advances the database to schema version 7. Group texts and files restored from backups, files sent by delegated devices, and entries migrated from older databases remain ineligible for cancellation. A dispatch attempt closes file cancellation even when the route rejects the offer. This is not a recall after dispatch, and does not cancel work on an independent device that has already sent a copy.

Run the targeted regression tests from the repository root.

```sh
cargo test --workspace --locked --test engine --test lifecycle --test simulation
```
