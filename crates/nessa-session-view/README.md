# What a conversation is to whoever reads it

The view, the plan, the summary a list shows, a catalogue entry and the scope a
passive read is admitted for. The gateway writes these and a device reads them,
so both ends check with the same functions.

```text
nessa-conversation, nessa-projection, nessa-gateway ──▶ nessa-session-view ◀── nessa-client-core, nessa-device-client
nessa-session-view ──▶ nessa-conversation-core, nessa-auth-core, nessa-types, nessa-sync
```

Arrows are compile-time dependencies.

**Admission rule.** Values, their checks, and `FenceCapture`, the port a deletion
tells its committed fence to: no IO, no wire frames and no runtime.
Running a conversation belongs in `nessa-conversation`, and folding its records
into a view in `nessa-projection`.
