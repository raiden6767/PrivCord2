# Outbox capacity

A device admits up to 4,096 pending recipient deliveries from local sends. A direct message or file uses one slot. A group send uses one slot per recipient. Text, files and scheduled sends share the limit. When a new send cannot fit, it stays out of the outbox and the app reports that the queue is full. A scheduled send that encounters the limit stays scheduled.

Delivery receipts and cancellation free slots. Retrying an existing pending delivery reuses its slot. Private notes to yourself and sends with no recipients consume no slots. An imported queue or work restored from another linked device is kept even if the existing count is already above the limit. New local sends are refused until enough slots become available. Mesh, relay and file-byte limits use their existing controls.

The 8 GiB retained attachment cap applies to sends as well as receives. The engine checks the cap before beginning an upload and again before committing it. Direct in-memory sends also check known free disk space. A rejected attachment leaves existing pending deliveries intact. The cap counts stored files once regardless of how many people are due to receive them. It does not reserve space for every concurrent partial transfer.

There is no storage or wire schema change. Rolling back removes the admission limit and keeps pending messages readable. Delivery expiration is separate from this capacity policy.
