# Outbox capacity

A device admits up to 4,096 pending recipient deliveries from local sends. A direct message or file uses one slot. A group send uses one slot per recipient. Text, files and scheduled sends share the limit. When a new send cannot fit, it stays out of the outbox and the app reports that the queue is full. A scheduled send that encounters the limit stays scheduled.

Delivery receipts and cancellation free slots. Retrying an existing pending delivery reuses its slot. Private notes to yourself and sends with no recipients consume no slots. An imported queue or work restored from another linked device is kept even if the existing count is already above the limit. New local sends are refused until enough slots become available. Mesh, relay and file-byte limits use their existing controls.

The 8 GiB retained attachment cap applies to sends as well as receives. The engine checks the cap before beginning an upload and again before committing it. Direct in-memory sends also check known free disk space. A rejected attachment leaves existing pending deliveries intact. The cap counts stored files once regardless of how many people are due to receive them. It does not reserve space for every concurrent partial transfer.

New and manually retried direct texts have a seven-day automatic delivery window. Expiration frees the delivery slot and retains the text with the existing failed-delivery status. An explicit retry starts another window. Native backups preserve the deadline, and relay reposts request a TTL no longer than the remaining window. Expiration cannot retract a copy already received by a peer. Group messages, files and undated legacy queue rows keep their existing retry behavior.

Use **Cancel and remove queued send** in the Android or desktop message menu to stop retries for your queued direct text. The engine checks that the text is still queued, then removes the local message and outbox row together. The removal syncs to linked devices. Cancellation stops future attempts from this install. A copy already handed to a relay, peer, or linked device can still arrive.

Database schema 6 adds the optional deadline. Upgrade retains existing rows and saves a copy of an older database before migrating. Older builds reject a schema 6 database. A rollback requiring the pre-migration database also requires accounting for changes made after the upgrade.
