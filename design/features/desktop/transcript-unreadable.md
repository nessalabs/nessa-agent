# Unreadable transcript record placeholders

## User intent

When a saved conversation opens with unreadable records and truncated gap
reporting, the desktop transcript preserves surrounding readable turns, renders
each unreadable record in order with `"Couldn't read this part of the
conversation"` and an empty `data-unreadable-report` slot containing no
button, ends with `"More parts of this conversation couldn't be read"`, and
suppresses empty-welcome, whole-chat unread, and omitted-history notices.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Desktop verification](../../../docs/state/feature-verification.md)

## Requirements

- **UNREADABLE-001**: Unreadable conversation records render inline around readable turns with `data-unreadable` and `data-unreadable-report=""`, followed by the overflow line, without whole-chat or empty-state notices.
  Required scenarios: unreadable-records-inline-with-overflow-line

## Plan

- [x] `spec-test` Eval story driving the real desktop workspace against a scripted `/browser/session` gateway returning unreadable records and `unreadableTruncated: true`.

## Verification

- `verification/eval/desktop/stories/transcript-unreadable.ts`
