# What the desktop's cloud screens read

## User intent

The new screens for publishing, copies, the account key and usage all show
things that Nessa Cloud decides. They are built at the same time as the gateway
and the cloud that will answer them. So the desktop says first what each screen
reads and what a person can change, as ports it owns. A stand-in answers those
ports with sample data for every state in the
[mock](https://claude.ai/artifact/EapuWRqJ8Jj4J6xq6pg6nw), and the gateway's
adapters replace it later without changing a screen.

A person has to be able to trust what a screen says after they press a button.
A press must not be done twice because its answer was lost, and the screen must
not say that a change is done and then show the old state.

## Sources

- Ports: `src/desktop/publish/application/ports.ts` and
  `src/desktop/cloud/application/ports.ts`.
- What a screen holds: `src/desktop/cloud/model/held.ts`, over the numbered
  reads of `src/desktop/teams/model/team-reads.ts`.
- Stand-ins: `src/desktop/{cloud,publish}/adapters/in-memory`.
- The gateway's side: the `page.*`, `copies.*`, `accountKey.*` and
  `nessaCloud.usage` methods. `src/desktop/cloud/adapters/gateway` reads usage,
  copies and the account key; `src/desktop/publish/adapters/gateway` connects
  `PublishSource` to `page.*`.

## Observations

- `held` is the last value read and the state of the one change a screen may
  have open: none, sending, unsure, confirming or refused.
- A press is one `send`. Its id is made once and goes with every retry.
- "The answer was lost" covers an unanswered call, an answer that cannot
  be read and an outage of the cloud. In each, the change may have happened.
- A stand-in's weather is what every call to it meets: fine, slow, offline,
  absent, malformed, lost, in an outage or refused.

```mermaid
stateDiagram-v2
    [*] --> none
    none --> sending: press
    refused --> sending: press
    sending --> confirming: done
    sending --> unsure: lost or unreadable answer, or an outage
    sending --> refused: refused
    unsure --> sending: retry, same id
    sending --> unsure: a retry was refused, the first send is still open
    unsure --> none: dismiss
    refused --> none: dismiss
    confirming --> none: a later read answers, or says the thing is gone
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Which answer to a read is the newest | `teams/model/team-reads.ts` |
| Whether a press may be sent, and that a retry keeps its id | `cloud/model/held.ts`; the id is made by `cloud/application/held-source.ts` |
| Whether a change was done | the port's source, which remembers request ids |
| What a page, its people, copies, the key and usage are | the port's source |
| The longest address name, limits, and whether publishing is stopped | the port's source; `null` is no limit |
| Whether another computer is awake | the gateway connections; the copies adapter passes it on |
| The recovery code | the vault, not the account key port |
| Who may do what | the gateway, through Cedar; a screen shows its refusal |
| The agent's question before it publishes | an ordinary approval in the transcript |

## Requirements

- **CLOUDUI-001** [property]: A press is done at most once. A retry carries the same id, and one id carries one change.
  Required scenarios: every-order-of-answers, retry-with-a-new-id-is-caught, a-server-that-forgets-is-caught, same-press-again, id-used-twice, lost-answer, try-again, every-way-out, offline-retry
- **CLOUDUI-002** [property]: A change that was done stays open on the screen until a read asked after it is answered, so the old state is never shown as the result.
  Required scenarios: an-early-read-is-caught, told-of-changes, settled-by-reading, changed-elsewhere, deleted, reads-again-when-told
- **CLOUDUI-003**: An answer to another change, to an earlier read, or to a screen that closed changes nothing.
  Required scenarios: another-changes-answer-is-caught, reopened-screen, closed-and-opened, opened-twice
- **CLOUDUI-004**: Every refusal says its kind. A lost or unreadable answer and an outage may have happened; a refused first send changed nothing. A refused retry leaves the first send open, because the retry may have been refused before anyone looked at its id.
  Required scenarios: typed-refusal, malformed-answer, a-refused-retry-is-caught, an-outage-is-caught, reads-after-a-refusal
- **CLOUDUI-005**: Each stand-in can be fine, slow, offline, absent, malformed, lost, in an outage or refused, and keeps the port checks that a gateway adapter must keep.
  Required scenarios: slow-answer, window-weather
- **CLOUDUI-006**: The sample window opens with `?cloud=<state>` on every cloud state of the mock, and with `&cloudWeather=<weather>` on every weather. An unknown name is refused, and a window that names none has no cloud parts.
  Required scenarios: mock-scenes, scene-opens, trip-standing, key-standing, real-versions, unknown-scene, no-scene
- **CLOUDUI-007**: A page is open to everyone, to anyone with its link, or only to the people on its list. Going link only gives it another address and a link of its own, which only the page itself says. The link can be made anew, ends with the choice, and turns copying, search and reading by our servers off. Going private keeps the people on its list and no one else, gives it another address, keeps only the version people see, and ends opening by link, search and reading by our servers. Servers read a private page only after its owner lets them. A page that cannot change says why in `accessFixed`, and changing it anyway is refused.
  Required scenarios: shared-content, going-private, going-public, by-link, other-mode, paused-mode, private-stays-private, servers-read
- **CLOUDUI-008**: Limits come from the source. A page over the limit is refused with the limit, and no limit is `null`. A page taken down still counts until it is deleted.
  Required scenarios: page-limit, meter, usage-follows
- **CLOUDUI-009**: An artifact's place is one of published, synced or only here. A page taken down is not published.
  Required scenarios: copy-states, every-page, locked-copies, one-place, published-among
- **CLOUDUI-010**: Publishing, updating, drafts, going back, taking down and deleting act on the page the person saw. The page, its shared part and each person have their own change number, and a change over an older one is refused.
  Required scenarios: first-publish, taken-address, stale-page, stale-parts, down-and-back, down-other-mode, deleted-page, go-back, two-versions, builder, draft, draft-checks, clash-stays, address-name, visit-span, visit-total
- **CLOUDUI-011**: The account key opens with the vault's recovery code or an approval. Both computers show one number once the other computer has answered, and the person confirms it on both. A request ends by itself. Servers may unlock only after the person says so.
  Required scenarios: recovery-code, approve-number, request-expired, request-ends, asking, asking-expired, servers, create, key-opens-copies, copies-need-a-key
- **CLOUDUI-012**: Publishing through a gateway says why it is stopped before the press, gives each refusal of the gateway its own meaning, and sends a retry as the same call. A change that was sent again after a lost connection and then refused may still have happened. A read follows a change made here, a return to the window and a timer. The list of published pages is one computer's: at the page limit it is the list of the computer that holds the artifact.
  Required scenarios: pages-of-one-computer, refusals-told-apart, stops, same-press, not-yet, people-not-yet, one-gateway-signed-out, no-client, follows, connection-loads-when-used
- **CLOUDUI-013**: Merging takes the live version over yours and asks the app's own chat, once for each press, to put both together and not to publish. When that chat stops without a merged version, the screen says so, and asking again takes nothing twice.
  Required scenarios: merge-asks-the-chat, merge-stopped, merge-superseded, merge-no-chat, merge-just-asked, one-answer
- **CLOUDUI-014**: A window on a gateway reads and changes copies through it, with every page and each refusal's own reason. Each artifact is asked for on its own computer. Where that computer has no Nessa Cloud account its artifacts say off, and one that can't be reached fails the read instead of guessing. It asks again every 30 seconds, every 5 while copies are on their way, and when the window is returned to. Its code is loaded by the first question.
  Required scenarios: connection-loads-when-used, whole-lists, each-on-its-own-computer, opened-in-pieces, asked-again, gateway-refusals, turned-on-in-the-window
- **CLOUDUI-015**: A refusal for a limit says which one it is, and whether waiting or a higher plan helps, in the service's own words for both. Nothing works a refusal's limit out again from the usage. Before a first publish nothing was refused yet, so the Share box looks at the usage and says no more than that shows. Where the service doesn't say which limit, or whom a pause is for, the screen doesn't either. A pause for everyone is told apart from one for the account.
  Required scenarios: says-which-limit, says-what-helps, the-older-refusals-say-the-same-limit-and-no-more-than-the-service-did, a-limit-reaches-the-app-and-an-agent-as-the-service-said-it

## Alternatives

- A read inside the answer to each change. The answer and the next read could
  arrive in either order, so the screen would hold two copies of the truth. A
  change's answer says only that it was done.
- One port for all of Nessa Cloud. The four parts arrive from different gateway
  areas at different times, and a window may have one without the others.
- Asking whether an address is free before publishing. The answer could be old by
  the time the person presses Publish, so only publishing says it is taken.
- Showing a change before it is done. A refused publish would have shown an
  address that does not exist.

## Plan

This slice draws nothing. The mock's other states are not cloud data, so other
chunks own them: `open-*`, `doc-guest*`, `build-copy` and `library-web*` are
nessa.page's own pages, `tab-*`, `settings-*`, `plugins-*` and
`library-folders` are window state, `chat-delete` belongs to the chat, and live
cursors in a doc come from the doc's own connection.

A gateway adapter is added by writing it beside its part, running
`cloud/testing/part-contract.ts` (and `publish/testing/publish-contract.ts` for
publishing) against it with a scripted client, and naming it in
`src/desktop/dependencies.ts`.

### What the gateway's methods do not say yet

The adapter settles these,
and the screens do not depend on how:

- **Changes made elsewhere.** `follow` promises that a change made on another
  computer is heard. There is no event for it yet, so an adapter asks again on a
  timer until there is one. `changed-elsewhere` in the shared checks holds it to
  that.
- **Merging two versions.** The adapter turns `merge` into a `page.checkOut`
  over the newest version here and an ordinary message to the app's chat, both
  under the press's id. `page.standing` names your version in `merging` until a
  newer one is saved, also when the window closed before the message went. The
  chat's own run then says which it is: working or waiting for the person is
  merging, idle is failed. A chat has 10 seconds to start after it was asked. `clash.change` is
  made from the live release, the newest version and `merging`, so it moves with
  every publish by someone else and with the start of a merge. Asking again
  after a failure keeps the number. The adapter never answers `merged`: once a
  newer version is saved, the page has an ordinary version ready to publish.
- **One answer about versions.** `building(page)` takes a page already read and
  answers the version ready to publish together with the clash. The gateway's
  adapter takes both from one `page.standing`, so a version is never shown with
  the clash of another one.
- **Bringing an app here.** `bring` is `page.copy` or `page.checkOut`. A
  checkout, for `merge` too, sends the `access` that the change carries, which
  is what the screen showed, and never one read again at the press. Until
  `page.checkOut` takes it, the adapter reads the page first and refuses with
  `changed_since` when the two differ. The same
  request answers with the same artifact and version however often it is sent.
- **Who published first.** `clash` names both people by id as well as by name, so
  their pictures match the ones in the list of people.
- **Drafts.** `hasLive` says whether the version people see is in the draft.
- **What an offer suggests.** No method answers it. An adapter makes the name
  from the title, takes the longest name from the schema of `page.publish`, and
  starts with the mock's first rules. Whether another computer is awake is
  optional, because no method says that either.
- **One artifact by its id.** No method reads it, so the adapter walks
  `artifact.library` until it finds it: O(artifacts) at worst for each read.
- **Whole lists.** `standing().computers`, `publishedAmong` and `statesOf` are
  whole for what was asked, so an adapter reads every page. `visits` has one row
  for each day asked for, with zero for a day nobody came.
- **Refusal codes.** `stale_change` and `already_published` are `changed_since`: another window or
  computer was first. `publish_unconfirmed` and
  a socket that closed before its answer are `unanswered`.
  `nessa_cloud_upstream_unavailable` and storage or audit failures are
  `unavailable`. Both count as "may have happened". For copies and
  the key the cloud saves some changes before it can confirm them. For pages
  `nessa_cloud_upstream_unavailable` says that nothing was sent, and sending the
  same press again is right there too. `nessa_cloud_not_connected` is `signed_out`, `vault_locked` and `account_key_missing` are `locked`, every
  `*_not_found` is `gone`, `not_available_yet` is `not_available`, and an address
  refused as `invalid_request` is `address_not_allowed`.
  `version_cap` and `library_limit_reached` are `limit_reached`.
  `not_publishable`, `unpublished_versions` and `copies_off` keep their names.
  `not_live` and `account_key_exists` are `not_allowed`, and
  the next read shows why. `not_copyable` and `copy_unreadable` are
  `not_available`. `request_conflict` is `not_allowed`: a press never reuses an id.
- **Changing between public and private.** The cloud takes the page down and
  removes every version. The person asked for the same page in the other mode, so
  the port promises that the version people see is up again when the change is
  done, also when the page was taken down before. The gateway publishes it again
  as part of the change.
- **An app with shared content.** The gateway moves what people added along to
  the other mode. One that can't, because it could not start that part, says
  `accessFixed: "shared_content"` and refuses a change as `shared_content_stays`.
- **A page taken down.** `releaseId` and `liveVersion` stay on the release people
  saw last, so a screen can bring back exactly that one with `make_live`.
- **What an address may be.** A page carries the same `address` an offer does,
  so going public suggests a name without a second question.
- **Another address for a public page.** The cloud names an address when a page
  is first public or goes public again, and has no command that moves a public
  page. The port has none either.
- **A private link.** `url` is the whole link, with the page's name after `#`.
  The gateway adds that part, and no server is sent it.
- **The name rule.** `nameFault` helps while the person types. The cloud's
  `PageName` owns the rule and refuses a name whatever the desktop thinks.
- **Closing a screen.** It forgets a press that is still open. The next screen
  shows what the server says, and the server refuses a repeat over an older
  change number.

## Verification

`src/desktop/cloud/model/held.test.ts` runs the reducer against a client, a
network and a server in every order within two sets of bounds: two presses with
two sends and two reads, and one press sent three times with three reads. A
send may be answered, lost, answered too late or refused before the server
looks at its id. Both searches end by themselves, and six broken variants must
each fail.

The same port checks run against each stand-in. The sample window is opened in
Chromium on each state by hand for this slice; stories for the screens come with
the chunks that draw them.
