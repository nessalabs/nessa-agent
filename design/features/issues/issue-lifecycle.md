# Issues: open, number, move and split

## User intent

An issue is a durable piece of work in a project, and threads do the work
(issue-lifecycle: `docs/state/services/gateway/issue-lifecycle.md`; issue
#1540 tracks the build). Issues are the third workspace layout's feature and
nothing fundamental changes for the rest of Nessa (Saurav, 2026-11-29;
Saurav, 2026-11-30: "Issues = views + the issue feature only"). An issue's
number is counted per owner, a person or a group, across all its projects
(Saurav, issues rekey, enterprise piece 1 phase 3, nessa-agent#1667).

Handing the lead to a thread starts the work, only the lead moves the
status, a helper posts and asks, and closing ends every assignment so the
next write from those threads is refused (issue-lifecycle). Every write,
by a person or a thread, names the version it read and is refused as stale
when that version has moved, so two windows open on one issue cannot undo
each other (issue-lifecycle). A write that is refused leaves nothing behind:
opening an issue with a new lead thread that is then refused deletes the
thread it started (issue-lead-brief: `docs/state/services/gateway/issue-lead-brief.md`).

A lead may split part of its work into a sub-issue that opens in Todo with
nobody on it, in the same project, for the person to hand out; the parent's
timeline names the child, and the parent shows how many issues sit under it
and how many are done (issue-lifecycle, issue-timeline:
`docs/state/services/gateway/issue-timeline.md`). Parent links stay a tree,
at most 8 levels deep, in one project (issue-tree:
`docs/state/services/gateway/issue-tree.md`).

An issue's timeline is read newest first and followed for new entries, and
no entry is missed or shown twice; a long comment that does not fit beside
newer ones comes cut, with its full
text one more read away (issue-timeline).

Who may do what is decided by the issue's Cedar policies: a thread on an
issue may read it, may post only while it is open, and only the lead moves or
splits an open issue; a person uses an owner's issues only when they are in
that owner, in its organization; a person reads linked GitHub work only while
holding the gateway's GitHub sign-in, and threads never do
(`crates/nessa-issues/src/infrastructure/cedar/policies.cedar`, the
policies' own stated intent; issue-linked-work:
`docs/state/services/gateway/issue-linked-work.md`).

## Requirements

- **ISSUE-001**: Issues opened one after another under the same owner show numbers that only go up, each number reads back to the same issue, and the owner-wide list holds every one of them with the same numbers, whichever project it is in.
  Required scenarios: number-reads-back-to-its-issue, owner-wide-list-shows-the-same-numbers
  Tier: pr
- **ISSUE-002**: Handing the lead to a thread on a Todo or Backlog issue moves it to Working; handing it on while Working or in Review keeps the status and the old lead is off the issue; closing it (Done or Canceled) leaves nobody on it.
  Required scenarios: hand-off-starts-the-work, hand-on-keeps-the-status, closing-leaves-nobody-on-it
  Tier: pr
- **ISSUE-003**: A person's edit or move based on a version that has since moved is refused as stale, and the issue does not change.
  Required scenarios: second-window-edit-is-refused-stale
  Tier: pr
- **ISSUE-004**: Opening an issue that is refused (a parent that does not exist) leaves no issue and no thread behind, and a new lead thread the agent refuses to start leaves no issue.
  Required scenarios: refused-open-leaves-no-thread, refused-thread-leaves-no-issue
  Tier: pr
- **ISSUE-005**: A lead's split opens a sub-issue in Todo with nobody on it in the parent's project, the parent's timeline shows an entry naming it, and the parent's sub-issue count and done count follow its children; a parent link that would make a loop, go past 8 levels or cross projects is refused and nothing changes.
  Required scenarios: split-opens-an-unassigned-child, parent-counts-follow-children, bad-parent-link-is-refused, cross-project-parent-is-refused
  Tier: pr
- **ISSUE-006**: A reader who pages an issue's timeline back from the newest sees every entry exactly once, in the order written, and a comment that does not fit on a page beside newer ones shows as a cut preview with its full size and reads back whole.
  Required scenarios: paged-timeline-shows-each-entry-once, long-comment-reads-back-whole
  Tier: pr
- **ISSUE-007**: Each issue Cedar policy's decision holds for every row of the table: a thread on an issue reads it, posts only while it is open, and only the lead moves or splits an open issue; a person in the issue's owner and organization uses it and nobody else does; a person reads linked GitHub work only in the owner and holding the sign-in, and a thread never does. Dropping any of these policies, flipping it, or dropping any of its conditions is caught by the table, except dropping the thread's GitHub forbid, which default deny already covers.
  Required scenarios: every-issue-policy-mutant-is-caught
  Tier: pr
- **ISSUE-008** [model]: In the model of hand-offs, closes, reopens and splits racing a thread's writes, the lead is never a helper, Working and Review always have a lead, a closed issue has nobody on it, and no write or split from an old version or a thread no longer leading is taken.
  Model rules: gateway-issue-lifecycle#LeadIsNotAHelper, gateway-issue-lifecycle#WorkHasALead, gateway-issue-lifecycle#ClosedHasNobody, gateway-issue-lifecycle#NoLateWrite
  Tier: pr
- **ISSUE-009** [model]: In the model of two writers setting parents and opening issues while the project's source changes, no issue is above itself, none sits deeper than the cap, and no top-level Nessa issue opens while the project takes its issues from GitHub.
  Model rules: gateway-issue-tree#NoLoop, gateway-issue-tree#NotTooDeep, gateway-issue-tree#TopLevelIsMirror
  Tier: pr
- **ISSUE-010** [model]: In the model of writers landing while a reader pages and follows, and of the store being recreated once, the reader holds every item between its cursors as it now stands, nothing older turns up once it is told there is no more, and no item shows twice.
  Model rules: gateway-issue-timeline#NoneMissed, gateway-issue-timeline#NothingOlderTurnsUp, gateway-issue-timeline#NoOverlap
  Tier: pr
- **ISSUE-011** [property]: However people open, nest, move and comment on issues, and whenever the gateway restarts between their writes, every issue the gateway acknowledged is still listed under the same number, at the acknowledged version with its acknowledged status and parent or at a later one, and no version is acknowledged twice, every listed issue keeps one number no other issue shows, each parent's sub-issue and done counts equal its listed children, and the issues stay a tree no deeper than 8 levels.
  Required scenarios: acknowledged-writes-survive, numbers-unique, counts-match-children, tree-stays-a-tree
  Tier: full

## Cedar divergence rows

ISSUE-007 is a `nessa-policy-table` table over
`crates/nessa-issues/src/infrastructure/cedar/policies.cedar`
(`docs/design/eval-suite.md`, Cedar table tests), in
`crates/nessa-issues/tests/infrastructure/policy_table.rs`. Its rows are
written from the intents above and cover the seven thread, GitHub and `use`
policies. The file's three share policies (`issue.person.share`,
`issue.share.read`, `issue.share.comment`) have no intent in this feature;
they are the enterprise area's, and `src/infrastructure/cedar/shares_tests.rs`
already decides every combination of share rows and who may share, and
catches all nine generated mutants of the three policies, so the table
leaves them out and its check skips their mutants. Of the 20 mutants of the seven policies the table catches 19.
The one survivor is `issue.thread.readGithub` dropped: the only permit for
reading linked GitHub work names a person, so default deny already refuses a
thread, and the forbid changes no decision. No row found the intent and the
code disagreeing, so nothing is waiting to be signed.

| Row | Principal | Action | Resource | Context | Intent says | Code says | Source | Signed |
|---|---|---|---|---|---|---|---|---|

## Chaos envelope

- ISSUE-002, ISSUE-003, ISSUE-005: quiet. Their guards are checked inside
  the store's one write transaction (issue-lifecycle, issue-tree), so the
  faults that matter are races, which the models ISSUE-008 and ISSUE-009 own.
- ISSUE-004: gateway stop between starting the thread and the issue write
  (issue-lead-brief: the gateway deletes the thread it started). Nightly.
- ISSUE-006, ISSUE-010: store recreated or restored while a reader holds
  cursors (issue-timeline, incarnation). Nightly.
- ISSUE-011: the gateway killed and restarted between any two writes
  (issue-lifecycle: every write is one store transaction, so a restart
  lands before or after it). Its model run draws restarts at the default
  rate on the merge and full tiers and the brutal rate on the chaos tier.
  The run works in the default project only, because a second project
  needs `agent.mock`; links across projects are ISSUE-005's
  `cross-project-parent-is-refused`, and a closed issue with nobody on it
  is ISSUE-008's model.

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| stress-steps/issue.mjs | a refused issue (parent that does not exist) leaves no thread | ISSUE-004 refused-open-leaves-no-thread | agent.mock (a lead thread to compare) |
| stress-steps/issue.mjs | a split from the lead at the version it read; the card counts its one child; the child's opening is on the parent's timeline | ISSUE-005 split-opens-an-unassigned-child, parent-counts-follow-children | agent turn |
| stress-steps/issue.mjs | each person comment lands, answered by an acknowledgement; a cut body reads whole | ISSUE-006 long-comment-reads-back-whole | gateway only |
| stress-steps/issueOwner.mjs | numbers only go up per owner, each reads back by number, the owner-wide list holds both with the same numbers | ISSUE-001 number-reads-back-to-its-issue (gateway only), owner-wide-list-shows-the-same-numbers (agent.mock, for a second project) | window half: IBOARD-003 |

## Assumptions for Saurav

- The visible number on an issue is the per-owner number, so two projects of
  one person never show the same number. The decision found is that issues
  are keyed by owner; no statement says people should see owner-wide rather
  than per-project numbers.
- When a lead's conversation is deleted, the issue stops naming it as lead
  (issue-lead-brief), and Working always has a lead (issue-lifecycle). No
  source says which status the issue then shows (back to Todo, or something
  else), so ILEAD-006 checks only that the lead is gone.
- The lifecycle page says a stale write is answered `issue_stale` "with the
  issue as it stands", but the refusal reaches the client with no details,
  so a window must read the issue again. ISSUE-003 checks only that the
  write is refused and changes nothing. Should the refusal carry the issue,
  or should the page say "read it again"?
