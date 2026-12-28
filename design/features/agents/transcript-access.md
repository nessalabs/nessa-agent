# Read conversation history from an agent or client

## User intent

After a switch, restart or fork, an agent should be able to look up earlier
words, tool activity and retained uploads on demand. CLI and client users
need the same reads, plus the root and immediate parent Nessa conversation
IDs for navigating a branch. Issue assignments stay on their assigned chat.

## Requirements

- **HIST-001**: read_transcript pages newest turns before an exclusive cursor, with optional tool activity. Check ordered pages, missing cursor, limits and tool omission.
- **HIST-002**: search_transcript matches case-insensitive literal text in saved messages and tool details. Check blank queries, matches and no matches.
- **HIST-003**: read_attachment serves a retained image or upload referenced by the selected chat. Check ranges, invalid offsets, foreign digests and released holds.
- **HIST-004**: rootSessionId is stable across switches and nested forks. parentSessionId identifies the immediate fork source and is absent on originals. Check A → B → C and restore.
- **HIST-005**: MCP, CLI and client calls use the same reads. Check agent tool admission and product catalog routing. No read opens a provider. [REVIEW-011](reviews-and-questions.md) says when an agent's read of its own chat needs no review.

## Plan

Reuse SDK committed history, projection, attachment holds and Cedar read
admission. The built-in MCP tools bind to their calling conversation; the chat
that leads a project may also name another chat of that project
([project view](project-view.md)). Product
methods take sessionId for the authenticated CLI, MCP catalog and clients.
A fork keeps its frozen carried text and source identity. Save the root with
the fork so deleting an ancestor does not change it. Never walk into a
fork's source for content. A fork's copied text has no copied upload holds.

| Order | Result |
|---|---|
| Read during append | Page only committed turns through a covered head. Older offsets stay stable. |
| Missing or incomplete history | Refuse incomplete evidence. A new empty chat has no turns. |
| Release between attachment ranges | Recheck the scoped hold for each read. |
| Fork followed by new parent turns | Show copied turns and the fork's own history only. |

## Adversarial review

Independent review required explicit disclosure, size and ancestry guards.
Use only public text and tool projections. Recheck access after reading,
reject unreferenced digests and revoked holds, bind cursors to admission order
and flag clipped results. Persist both identities on new forks and reject
missing lineage on restore. Do not infer an original from missing evidence.

## Session identity

- **HIST-006**: `whoami` binds to the calling agent session. CLI and signed-in MCP use `sessions.getIdentity` with a Nessa conversation ID. Check an active source, an attempted override, a fork and a foreign reader.
- **HIST-007**: Return title, committed agent/model and approval mode, fork IDs, active execution when known, accessible direct child threads and delegating parent when known, and guidance for useful tools. Check the ownership coordinator against a spawned child and distinguish it from fork lineage.

Read the current metadata and summary without opening a provider. Use the SDK
ownership coordinator for direct relationships and recheck Cedar for each
related conversation. Limit the family to one bounded page with an explicit
truncation flag. Use task guidance rather than implying that a suggested
tool is allowed or a provider has attested to its serving model. A CLI caller
identifies its chat explicitly. No selection from global last activity.
