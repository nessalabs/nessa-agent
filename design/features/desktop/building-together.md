# Building an app together

## User intent

Saurav asked for apps that people build together and publish as one link
([plan](https://claude.ai/artifact/H6ju9RK5aBNpp3TDsjgxhR),
[mock](https://claude.ai/artifact/EapuWRqJ8Jj4J6xq6pg6nw), states
`build-builders`, `build-draft`, `build-merge` and `build-copy`). Each builder
works in their own Nessa with their own agent. So two people can change the same
app at once, and neither should have to think about it: what someone already
published must still be there after the other publishes. They can try a change
together before everyone sees it, and anyone the owner allows can take a copy
and make it their own.

## Sources

- The port and its samples: [what the cloud screens read](cloud-contract.md).
- The gateway's side: `pages.listPeople`, `pages.publishDraft`, `pages.closeDraft`,
  `pages.createArtifact` and `pages.copy`.
- What a press does when its answer is lost: `src/desktop/cloud/model/held.ts`.
  These screens add no second rule for it.

## Observations

- **Building** is one look at a page: the page, then in one answer the version
  ready to publish and whether someone published in between (`clash`). The page
  is read first. A publish names the page's
  change number from that look, so a publish by someone else after the look is
  refused by the cloud. Read the other way round, the number could be newer than
  the answer about the clash, and the publish would take the other one out.
- A **merge** names the clash it is for by the clash's own change number, which
  moves when someone publishes again and when a merge starts, ends or fails. So a
  merge that never arrived is told apart from one that ran and failed.
- A merge, and getting an app one builds, bring the live version here. Both say
  whether the page was **public or private** when they were pressed, and are
  refused if that has changed since.
- A **draft** says whether the version people see is in it (`hasLive`).
- A **copy** or the app itself is **brought** to this computer, and the answer
  names the artifact to open.

```mermaid
stateDiagram-v2
    [*] --> settled
    settled --> behind: someone else publishes
    behind --> merging: Merge with agent
    merging --> merged: the agent saves a version with both
    merging --> failed: the agent could not
    failed --> merging: Merge again
    merged --> behind: someone else publishes again
    merged --> settled: Publish
    behind --> behind: someone else publishes again
```

```mermaid
stateDiagram-v2
    [*] --> none
    none --> open: Test it first
    open --> open: Update draft
    open --> old: someone publishes after it
    old --> open: Update draft, from a version with both
    open --> none: Publish draft or Close draft
    old --> none: Close draft
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether a version has the live one in it | the gateway; `clash` and `draft.hasLive` carry its answer |
| Which publish is offered, and over which change number | `publish/model/building.ts` |
| Whether a press is open, lost or refused | `cloud/model/held.ts` |
| Whether the page still waits for a lost press | `buildingAwaits` and `peopleAwait` in `publish/model/building.ts` |
| Who may invite, remove and publish | the gateway, through Cedar; a screen leaves out what the person's role cannot do and shows a refusal |
| A person's row, and where these pieces are mounted | `person-row.tsx`, the Share box and page settings in `publish/ui` |

## Requirements

- **BUILDUI-001** [property]: Publishing from these screens never takes out a change that people already saw, in any order of publishes, reads and merges by two people.
  Required scenarios: two-builders, page-read-first, clash-read-first-is-caught, unmerged-is-caught, old-draft-is-caught, both-changes-go-live, draft-has-live, draft-closed, merge-over-clash, merge-access-seen
- **BUILDUI-002**: The two-changes box says who published first, then that the agent is merging, that both changes are in, or that merging failed. It publishes only the merged version, and closing the box does not stop the merge.
  Required scenarios: behind, no-note, merging, merged, merged-through-the-gateway, merge-through-the-running-gateway, merge-failed, reopened, merged-again, merged-in-another-window, one-answer, answers-held-up, read-apart-is-caught, later-version, invite-a-builder-then-merge-and-publish-in-the-window, invite-a-builder-then-merge-and-publish-in-the-window-webkit
- **BUILDUI-003**: Builders are the owner and the people with the build role. The owner invites by email and removes; a builder sees the same list without either. The list is whole, and each person has the same row as under People, with the number to compare while they wait for access.
  Required scenarios: owner-list, builder-list, waiting-builder, whole-list, invite, already-invited, remove, who-builds
- **BUILDUI-004**: While a draft is open, the app shows a strip that names it and publishes it. A draft without the live version in it is not offered for publishing. A builder can start one from a version that is not published, update it and close it. A press that would take out another builder's draft says that it replaces it.
  Required scenarios: strip, publish-draft, old-draft, start-draft, update-draft, close-draft, other-builders-draft
- **BUILDUI-005**: Making a copy, or getting an app one was invited to build, brings one artifact, however often the answer is lost, and opens it once. A copy says that nothing people wrote comes along, and is asked for by the page's address alone: what follows `#` in a private link stays here. The folder or project it goes to is sent with it.
  Required scenarios: copy-opens, copy-lost-answer, copies-off, link-only, copy-place, get-app, get-app-access-seen, get-app-lost-answer, unpublished-versions, left-early
- **BUILDUI-006**: Every refusal is said in words where the press was. A lost press is offered again, as the same press, only while the page still waits for it. Once the page shows that it went through or that someone was faster, the screen goes on from there. It never says that nothing changed, and a lost press never holds up another one about the same thing: people, or versions. A lost press about something else on the page holds these back until it is asked again or put aside. When a page cannot be read again, the screen says so and offers to read it.
  Required scenarios: every-refusal, lost-answer, awaits, answer-seen, moved-on, not-read, not-read-again

## Alternatives

- Choosing which change to keep, line by line. People build these apps by
  asking an agent, so most have never read the code. The agent merges and the
  person looks at the result.
- Letting a second publish win. It is one press less, and it silently drops a
  friend's work.
- Putting drafts in the list of versions. A draft is not something people see,
  and going back to one would publish it.

- Keeping several open drafts. A page has one, so publishing another replaces it.
  The other builder's version stays in their own Nessa. The button says "Replace
  draft" when the open one is not from this computer.
- Putting a person's picture on the first line of their row, as Teams does. The
  agreed mock centres it on both lines, so these rows do too, and the coherence
  probe reports them.

## Plan

- `src/desktop/publish/model/building.ts`: the decisions, pure. Each is O(1) but
  picking builders, which is O(people).
- `src/desktop/publish/application/building.ts`: reads the clash of a page, the
  whole list of people (O(people) time and space), and brings a copy.
- `src/desktop/publish/ui/builders/`: the Builders tab, the strip, the
  two-changes box and the copy box.
- `PublishSource.bring` and `PageDraft.hasLive` join the port, its stand-in and
  the shared checks.

Asking the agent to merge is one `merge` change here. The gateway's adapter turns
it into a checkout and an ordinary message in the app's chat.

The gateway never says that a merge finished: the clash is gone and a newer
version is ready. A two-changes box that saw the merge running (`stepAfter`) then
says that both changes are in. One opened later shows the version as any other
that is ready. The sample `build-merge-quiet` ends a merge the same way, so the
window story runs both.

A quick agent can be done before the page is read even once while merging. So
the box also counts its own press as a merge running until a read says otherwise
(`watchMerge`). A refused press takes back only what it added.

The version ready to publish and the clash come in one answer
(`PublishSource.building`). Read apart, the agent could save between them, and
the box would call a version merged that has only the other person's change, for
example when the same person merges in a second window. Only the page's change number
is read before, which at worst refuses the publish.

While a merge runs, the open box reads the page again every three seconds; the
window's own reads are 30 seconds apart. When two reads overlap and the older
answer arrives last, the box can go back to merging, or close and leave the
version to the Share box, until the next read. The version is never a wrong one,
and a publish over a page that has moved on is refused.

## Verification

`src/desktop/publish/model/building.test.ts` runs the production decisions
against two builders and a cloud that checks only change numbers, in every
order within its bounds. Three broken screens must each fail. The same file runs
the two-changes box through every order of two merges in it, one in another
window, another publish, overlapping reads and lost answers; a box that reads the
version and the clash apart must fail. The screens run
against the stand-in in Vitest. `verification/eval/desktop/building-together.ts`
plays them where they are mounted, in Chromium and in WebKit: the Builders tab
(BUILDUI-003), the two-changes box from the Share box (BUILDUI-002) and the strip
above the app (BUILDUI-004).

`verification/eval/desktop/stories/merge-through-gateway.ts` does it against a
running gateway and a pretend cloud, with a slow and with a quick agent: another
builder publishes, the agent merges both changes, and publishing them puts both
on the page.
