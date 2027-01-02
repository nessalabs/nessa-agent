# Feature: The sessions area reaches chats through its own ports

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "build this safely the goal
is to maximally cover this decrease our build times and blat raidus for any
change use DDD to properly seperate concers and build hexagoanl design and
dependency inversions and such so we can maximally test everything". It is part
of [#2634](https://github.com/nessalabs/nessa-agent/issues/2634), piece P.

Today every chat method is one arm of one function in nessa-gateway that calls
one service with everything on it. An edit there recompiles 233,000 lines, and
no arm can be tested without a gateway and that service. After this, a chat
method is a typed handler in `nessa-gateway-sessions` that knows small traits of
its own: a door that says whether the caller may touch the chat, and what to do
with it. A handler's tests need no gateway, disk or network; the shared tests
use a temporary folder where the real store needs one.

## Observations and assumptions

- Who may touch a chat is decided by functions of nessa-gateway: whether a paired
  phone may use it, and whether it is another gateway's copy that is only read
  here. The door is one question in front of them. Their rules and Cedar's stay
  where they are.
- The door names the person the work is done as. A person a share let in works
  as the chat's owner, so a handler never works that out from the connection.
- The conversation service says why it refused. `refused_command` in
  nessa-conversation says, once for each command, whether it did nothing.
  Which refusals can only come before the first write was read from the
  service's code. Every other refusal is "unknown", also when nothing happened.
- For a new chat, "nothing happened" means that nothing was said in it. A chat
  whose agent did not start may be on record, and the same request opens it.
- The same word can come before or after the work. "Deleted" from a send is a
  refusal, but a send that was already taken can end with it too, when the chat
  is deleted meanwhile. Only the service knows which, so it marks a failure that
  came after the work began (`AfterItBegan`). The word sent stays the same.
- An answer speaks of its own call, never of an earlier try of the same request.
  A repeat that is refused at the door says that nothing happened, and that is
  true of the repeat. A caller that lost an earlier answer still doesn't know
  about that try, and only the caller knows that there was one. Until a repeat
  succeeds or the chat is read, it has to keep saying so.
- A mode, model or agent choice that finds its request id on record for another
  choice counts as begun: the service can't tell there whose record it is.
- Setting a chat's profile first writes when the chat is bound to it. Everything
  that can be refused with a reason of its own is checked before, and a store
  that gave no answer is unknown.
- A webhook's place in a chat's record is asked for while the caller's
  credential is held. The hold is taken once, before anything is read, and kept
  until the answer is made: asking for it again while a change of the credential
  waits would wait for itself. The work is kept by the webhook runtime, so it
  ends also when nobody waits for it any more.
- A question put to a project's owner about its rules is saved first and then
  written into the chat's record. A refusal of the second step is marked as one
  that came after the work began, because the question is already there.
- Deleting writes a mark first and cleans up after. Not found
  comes before any write, and a reused request finds the mark already there and
  leaves it as it is. A bad request can also
  come from ending an earlier deletion, so the adapter asks for the request's
  own check first and calls any later one unknown.
- The answer's `applied` says whether this request changed something. The
  refusal's `applied` says whether a failed one may have. They are two facts.
- A person's own app reaches these methods. An installed app, a guest and a
  visitor from another gateway are refused each of them before any handler, with
  two exceptions: an installed app may read its project's rules, and a guest and
  a visitor may read what a shared chat asked.

## Requirements

- **SESSAREA-001**: A change to a chat asks the door once, for this caller, chat and request, before anything is tried, and is done as the person the door names. It says what to ask of the policy when the chat is already deleted: a deletion may finish erasing it, any other change is asked as usual and refused. A door that stays shut is told as it says, nothing is tried, and the refusal says that nothing happened.
  Required scenarios: asked-once, shut, a-door-tells-why, works-as-the-person-the-door-names
- **SESSAREA-002**: A chat id that is none is refused before the door. Anything else wrong with the request is told only to someone the door let in.
  Required scenarios: bad-id, bad-title
- **SESSAREA-003**: A failed change says that nothing happened only when it was refused before its first write. A write that did not answer, a deletion left unfinished and work that broke are unknown.
  Required scenarios: lost-answer, write-fails-or-breaks, deletion-write-fails, deletion-unfinished, late-bad-request
- **SESSAREA-004**: Renaming, archiving, unarchiving and deleting a chat do the same through the stand-in and through the conversation service: a repeat changes nothing, a chat nothing was said in stays unlisted, a deleted chat refuses every change, the request that deleted a chat is known again, and nobody changes a chat that isn't theirs.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-005**: A deletion keeps the chat's files unless the request says to delete them.
  Required scenarios: not-said-or-said-no, said-yes
- **SESSAREA-006**: Reply styles do the same through the stand-in and through the conversation service: nothing chosen is plain, a channel follows the person's own level until it chooses, a choice is kept once under who made it, and a channel that isn't theirs is not found.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-007**: A reply style is answered as it is kept: the person's own choice for each role, the channel's when one is named, and the one that counts.
  Required scenarios: each-choice-is-answered-as-it-is-kept, a-channel-shows-both-levels
- **SESSAREA-008**: A change to reply styles is recorded under the person connected, their credential and this request.
  Required scenarios: a-change-names-the-person-and-the-request
- **SESSAREA-009**: A reply style request that makes no sense, or names a channel that isn't theirs, changes nothing and says so. One whose answer is lost is unknown.
  Required scenarios: a-request-that-makes-no-sense-changes-nothing, a-channel-not-found, null-is-refused, lost-answer
- **SESSAREA-010**: Remembered permission answers are listed and revoked only for someone whose membership, read for this request, makes them an owner here. A sign-in that is over and a membership that can't be read are refused before the rules are asked. A member is refused by the policy, which the rules ask first. Each refusal says that nothing happened.
  Required scenarios: owner-lists-and-revokes, member, sign-in-over, membership-unread
- **SESSAREA-011**: A revoked rule is gone once, and the revocation is recorded under the person connected, their credential and this request. One whose answer is lost is unknown, and a request id that can't be recorded changes nothing.
  Required scenarios: revoked-once, lost-answer, bad-request-id
- **SESSAREA-012**: A gateway that runs no conversations answers each of these methods with the code it has for that, and nothing is tried.
  Required scenarios: no-chats, no-reply-styles, no-permission-rules, no-voice, voice-without-chats, no-decisions, no-project-rules, no-running, no-sending, no-answering, no-history
- **SESSAREA-013**: Every cause behind a refusal by the conversation service is in the log beside its method and code, because the answer has room for one.
  Required scenarios: causes-are-logged
- **SESSAREA-014**: Through a running gateway, a person's app names, archives and deletes a chat, remembers an answer, lists and revokes it, and chooses a reply style, each answered as before.
  Required scenarios: a-chat-from-name-to-deletion

- **SESSAREA-015**: A deletion is answered with its own result for as long as one may take, which is longer than other methods get, because the chat's agent is stopped and asked to delete its session first. One that never ends is refused as unknown before the client stops waiting.
  Required scenarios: the-longest-deletion, a-deletion-without-end, before-the-client-gives-up
- **SESSAREA-016**: The live gateway and this area give one answer to whether a refused chat command happened, from one place, for that command. It says that nothing happened only for a refusal that comes before that command's work, or that the work itself reports as not applied. A command that isn't listed there can't tell.
  Required scenarios: refused-before-the-work, cannot-tell, same-words-after-the-work, said-by-the-work-itself, a-method-that-is-not-listed-cannot-tell, an-old-lease-resets-no-sandbox, a-send-whose-chat-is-deleted-as-it-is-taken-may-have-happened, an-accepted-send-that-cannot-be-described-may-have-happened, a-repeat-refused-by-a-deleted-chat-speaks-of-itself-only, a-steer-that-fails-after-it-was-saved-may-have-happened, a-start-fresh-that-stopped-the-agent-and-opened-none-may-have-happened, the-live-gateway-says-what-the-service-knows

- **SESSAREA-017**: A voice call about a chat starts only after the door lets the caller in. Until then nothing is asked of the provider and nothing recorded, and the refusal says that nothing happened. A request names either one chat or the waiting decisions.
  Required scenarios: let-in, shut, one-thing-to-talk-about
- **SESSAREA-018**: A call about the waiting decisions is told only the decisions of chats the caller may read. The automatic pick is paused once the call has started, and not before; from then until it ends, the conversation service itself knows that a call is live.
  Required scenarios: only-readable-chats, paused-once-started, not-started-not-paused, a-grant-not-recorded, the-service-knows-the-call
- **SESSAREA-019**: A read during a call needs the caller's own live grant, a decision that waits, and a chat they may read. Every read with a well-formed grant and decision is recorded with what it named and how it ended. One that can't be recorded isn't answered.
  Required scenarios: answered-and-recorded, each-tool-reads-what-it-names, no-live-grant, nothing-to-read, a-chat-not-theirs-to-read, not-recorded-not-answered, a-read-that-makes-no-sense
- **SESSAREA-020**: Only the person who began a call renews or ends it. The end of their last call ends the pause. An end that isn't written down is unknown and is left for the sweeper, and so is one that isn't recorded.
  Required scenarios: only-who-began-it, the-last-call-ends-the-pause, a-lost-stamp-is-left-for-the-sweeper, an-end-that-is-not-recorded
- **SESSAREA-021**: A refused voice key or call says that nothing happened only when that is certain: it was refused before a key or a call was tried, the vault is locked, there is no key, the key could not be read for a call, or the provider refused it. Saving or forgetting a key that the vault or the record did not answer is unknown, also when only the first read failed, and so is a call that the provider or the record did not answer.
  Required scenarios: the-key-is-kept-and-forgotten, locked, storage-gone, a-change-not-recorded, a-call-that-may-have-been-made
- **SESSAREA-022**: Waiting decisions do the same through the stand-in and through the conversation service: one waits for the person it was asked of and for nobody else, one not shown yet and a request for more access aren't told, a read needs the decision to wait in that chat, and the end of a pause never moves back.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-023**: Through a running gateway, a person's app saves a voice key, talks about a chat and about a waiting decision, reads for it, and ends the call.
  Required scenarios: a-voice-call-from-key-to-end

- **SESSAREA-024**: What a chat asked its person is told, and the automatic pick of one question held back or let go, only after the door let the caller in for that chat. A person whom a share let in does both as the chat's owner, and no other chat method of this area lets a share in. A visitor from another gateway and a guest reach only the reading. Explaining a decision and showing one anyway name the decision first and the chat only beside it, so they ask no door: the conversation service asks its own policy about that decision.
  Required scenarios: a-chat-tells-what-it-asked, a-pause-is-told-once, a-shut-door, the-door-is-asked-about-the-chat, who-the-door-lets-in-acts, a-person-let-in-by-a-share-reads-and-pauses

- **SESSAREA-025**: The log of decisions, waiting and settled, is told newest first, a page at a time and for one project or all. The overview counts the settled ones only, for one project or all. The reason a person gives for a decision is kept and told back. Each is asked for the person connected.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service, the-log-is-told-newest-first, the-overview-is-told, a-reason-is-told-back-and-kept

- **SESSAREA-026**: A refused change to a decision, the helper or a project rule says that nothing happened only when that is certain. Ids and values that can't be are refused before anything changes. A lost answer is unknown, a change whose answer doesn't fit in one frame is unknown, and so is a question refused after it was saved.
  Required scenarios: a-change-names-the-person-and-the-request, a-rule-change-names-the-person-and-the-request, what-cannot-be-is-refused-before-anything-changes, a-rule-that-cannot-be-is-refused, a-lost-answer-is-unknown, a-lost-rule-answer-is-unknown, a-change-too-large-to-tell-may-have-happened, a-question-refused-after-it-was-saved-may-have-been-asked

- **SESSAREA-027**: A change of the helper's settings names exactly one thing to change, and one made from an old revision is refused. A project follows the person's settings until it gets its own. What the helper sent back is listed and can be shown anyway once, while no other question of that chat waits, and a note it made is forgotten once.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service, each-helper-change-is-made, a-change-that-makes-no-sense-is-refused, a-project-can-have-its-own, the-queue-and-showing-anyway, a-note-is-forgotten-once

- **SESSAREA-028**: A read of a project's rules leaves out inactive rules and past wordings unless they were asked for. Each of the seven rule actions does the same through the stand-in and through the conversation service.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service, a-read-tells-only-what-was-asked-for, each-action-is-made

- **SESSAREA-029**: The lists of the log, the overview, the helper's queue, a project's rules and a changed rule are cut at a whole row to what one frame holds, and the answer says so: the log by the cursor of the last row it holds, the overview's notes by `notesTruncated`, the others by `truncated`. A log whose first row alone can't fit is refused as too large; the others leave such a row out. What a chat asked is at most 100 decisions and is never cut, so an answer that is still too large is refused as every method's is.
  Required scenarios: decision-log-fits-wide-rows-within-frame-and-emits-last-kept-rowid-cursor, decision-log-refuses-indivisible-oversized-single-row, decision-log-exact-max-payload-bytes-and-final-row-without-cursor-boundaries, helper-queue-and-overview-notes-fit-within-max-payload-bytes, decision-overview-fits-wide-projects-and-recent-within-frame, project-rules-fits-rich-history-and-worst-case-within-frame, rule-change-fits-escaped-history-within-frame

- **SESSAREA-030**: Through a running gateway, a person's app reads a waiting decision, holds back its automatic pick, explains it once settled, finds it in the log and the overview, changes the helper, and proposes and confirms a project rule.
  Required scenarios: decisions-from-waiting-to-the-log

- **SESSAREA-031**: How a chat runs does the same through the stand-in and through the conversation service: a model or an approval mode is changed once for one request, and the same request naming another is refused without saying whether anything happened; a model chosen for another agent, the model or the agent it already has, a fresh start of a chat that lost nothing and a new sandbox where there are none are refused and change nothing. Waiting turns change places only when all of them are named, a turn leaves once and only while it waits, a turn that missed no question isn't asked again, a closed chat can be closed again, a deleted chat says it is deleted, and nobody runs a chat that isn't theirs. A switch and a fresh start that are made, and a new sandbox, are seen only in the stand-in and in the service's own tests: the contract's chats have one agent and lose nothing.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-032**: The model, the agent, the approval mode, a fresh start, a new sandbox, the order of waiting turns, removing one, asking again what one missed and closing a chat each ask the door once and are done as the person the door names. A door that stays shut and a chat id that is none are refused and nothing is tried.
  Required scenarios: each-change-is-made-and-told, the-door-is-asked-once-and-names-who-acts, a-shut-door, a-chat-id-that-is-none
- **SESSAREA-033**: Each of these methods lists the codes it may be refused with. A code it doesn't list is answered as unavailable, keeps whether anything happened, and is in the log. An agent that exited is told with how it exited. What is refused at the door says that nothing happened. A method that may open the chat has as long as creating one, because an agent may have to start first. A new sandbox has as long too, because the old one is drained and removed first.
  Required scenarios: a-refusal-says-what-the-service-knows, what-the-service-may-meet-is-listed, an-agent-that-exited-says-how
- **SESSAREA-035**: A model or an agent that was not chosen, though its work began, is refused with the reason and with `selectionOutcome: notApplied`, which speaks of the whole request, while `applied` speaks of this call. It is said beside any reason, also one every method shares or one the list lacks. An approval mode whose waiting question could not be answered says what became of the question. A model or agent name that is none is refused after the door and nothing is tried.
  Required scenarios: a-choice-that-was-not-made-is-told-so, an-answer-that-failed-says-what-became-of-the-question, a-model-or-agent-that-is-none
- **SESSAREA-034**: Through a running gateway, a person's app changes the approval mode, puts waiting turns in another order, removes one, changes the model and closes the chat, and the turns run in the order they were given.
  Required scenarios: a-chat-is-run-from-the-app

- **SESSAREA-060**: A person's projects are listed in the order they were made, each once, over as many answers as they need. Being in no project is not a project and is not listed. Each row carries its place, its root and its owner; the files a project was given are paths on this gateway and are not told. A cursor that names no project of theirs is invalid.
  Required scenarios: only-made-projects, paged-each-once, goes-on-after, place-and-root
- **SESSAREA-061**: A project is made once for one request: the same request is answered with the kept project, and the same request asking for something else is refused. Its GitHub repository is set aside before the project is made, armed after it, and let go when no project was made. Two calls for one project never cross.
  Required scenarios: made-and-told, from-its-repository, not-without-its-repository, let-go-when-not-made, one-at-a-time, origins-same-as-the-service, same-as-the-service
- **SESSAREA-062**: Each reason a project's method is refused has its own code and says whether anything happened. What fails before the work changed nothing; a store that gave no answer, or a place that could not be read after the project was made, may have. What is no project, agent, owner or repository is refused before the service. An agent this gateway doesn't offer is refused before GitHub is asked, unless the same person or app already made the project under that request. An installed app cannot choose where issues come from and is not told. A group's project is made only while the registry holds its members still.
  Required scenarios: codes, lost-answer, before-the-service, app-names-issues, group-not-held, members-held-until-made, agent-not-offered, made-before-its-agent-left, an-apps-own-request, a-group-that-cannot-be-held
- **SESSAREA-063**: The coordinator, the agent and model, and the home are changed for the project that was named, and told as they now are. A home is moved only from the version that was read and only to a box this gateway holds.
  Required scenarios: settings, home-from-version, unknown-box
- **SESSAREA-064**: A project's icon is a small PNG, JPEG or SVG, or there is none. A picture is made to fit; an SVG goes as it is.
  Required scenarios: bound-is-the-schemas, svg, no-picture, png-and-jpeg-made-to-fit
- **SESSAREA-065**: A project's folder is packed, read in parts and put into a twin, which alone takes one. A pack that was replaced is gone.
  Required scenarios: pack-read-seed, not-a-twin, gone
- **SESSAREA-066**: The change of a chat's folder, a file of it and its guide are told only to who may see the chat; to anyone else the chat is not found. What git said goes in the details beside the code. A read that failed changed nothing.
  Required scenarios: same-as-the-service, not-theirs, git-said
- **SESSAREA-067**: A guide is kept for the version it was written for. A guide that was sent and not answered may have been kept, and so may one of a chat that is not found: the chat may have gone while its guide was kept.
  Required scenarios: kept-and-told, lost-answer
- **SESSAREA-068**: An upload is begun only in a chat this caller may act in, which the upload service asks before it gives a ticket. A file the chat holds needs none. Each refusal has its code; only a missing record leaves open whether a ticket was given.
  Required scenarios: stored-or-ticket, codes
- **SESSAREA-069**: A file arrives in pieces, in order, under its ticket, whichever connection a piece comes on. A piece out of order ends the upload. A repeat of the last piece, whose file was kept, comes out of order, under a ticket that is spent, or while too many uploads run, so each of those is unknown. Any other refused piece kept nothing, unless its record is missing, the store gave no answer, the chat went meanwhile or the upload broke off without an end.
  Required scenarios: arrives, out-of-order, whole-file-again, too-few-bytes, unknown-ticket, not-a-piece
- **SESSAREA-070**: Through a running gateway, a person's app makes a project once, changes its agent, its coordinator and its home, reads its icon, copies its folder into a twin, reads its change and keeps a guide for it, and attaches a picture whose pieces come on two connections. The agent sees that picture.
  Required scenarios: a-project-its-change-and-a-picture

- **SESSAREA-080**: Making, copying, sending, stopping, looking up and leaving a note do the same through the stand-in and through the conversation service: each is done once for one request, the same request with other words is a conflict, a receipt is found only for the request that was made, and nobody sends into or copies a chat that isn't theirs.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-081**: A chat is made in the approval mode that was named, or the one a new chat gets. A copy is made only of a chat the caller may read. A refused one leaves no chat.
  Required scenarios: a-chat-is-made-and-its-receipt-is-found, a-chat-that-may-not-be-read-is-not-copied
- **SESSAREA-082**: A turn keeps what it was sent with: its artifact, the client it came from and whether it was spoken. The time to its first word is measured from a send, never from a steer.
  Required scenarios: a-turn-is-sent-stopped-and-looked-up, a-turn-keeps-the-artifact-it-names, a-turn-keeps-its-client-and-whether-it-was-spoken, a-steered-turn-is-not-timed
- **SESSAREA-083**: A turn offers to remember an answer only to someone whose membership, read for this request, makes them an owner here. A membership that can't be read takes the offer away and never the turn.
  Required scenarios: only-an-owner-is-offered-to-be-remembered
- **SESSAREA-084**: A note is left once for one request and its state is told to who left it.
  Required scenarios: a-note-is-left-and-found
- **SESSAREA-085**: Showing, answering and cancelling what an agent asked do the same through the stand-in and through the conversation service: a review is shown in parts, an offset at or past its end is invalid, an answer or a cancellation ends it once and the next one finds it stale, and to anyone else the chat is not found.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-086**: Each of the fourteen sending and answering methods asks the door once, by its own name, for this caller, chat and request. A command is done as the person the door names and is recorded under the person connected, with whom it was started by: an owner, a grant or a share. A visitor sends nothing.
  Required scenarios: the-door-is-asked-once-and-names-the-method, a-command-keeps-who-sent-it-apart-from-whose-chat-it-is, an-answer-keeps-who-gave-it-apart-from-whose-chat-it-is, a-visitor-the-share-did-not-admit-commands-nothing
- **SESSAREA-087**: An id, a key, a choice of agent, a title or a receipt's operation that is none is refused before the service is asked. A receipt names only what its operation has.
  Required scenarios: a-malformed-request-reaches-nothing, a-malformed-read-reaches-nothing
- **SESSAREA-088**: What the service may refuse each of these methods with is on that method's list, and an agent that exited is told with how. A refused answer says nothing happened only while the choice still waits, and says what became of it (`selectionState`). A turn that was taken and then refused is unknown. A read never leaves a doubt.
  Required scenarios: what-the-service-may-meet-is-listed, an-agent-that-exited-says-how, a-refused-answer-says-whether-the-choice-is-spent, an-answer-is-certain-only-while-the-choice-waits, a-turn-refused-after-it-was-kept-is-not-called-untaken, a-read-never-leaves-a-doubt
- **SESSAREA-089**: Each end of an earlier part of a chat is a point or a turn, never both, and the later end is always named.
  Required scenarios: each-end-is-a-point-or-a-turn, an-end-named-twice-or-not-at-all-is-none
- **SESSAREA-090**: An answer, a cancellation and the answers to a question reach exactly what was asked, once, in the caller's words. A part that is shown is at most 32 KiB.
  Required scenarios: an-answer-reaches-what-was-asked, what-a-question-was-answered-is-kept, what-was-asked-is-shown-in-parts
- **SESSAREA-091**: A choice to be remembered is taken only from someone whom the policy of the rules lets make it, and it says whether an owner or a member made it. An answer for this once asks neither.
  Required scenarios: a-choice-to-be-remembered-names-who-made-it, a-choice-that-may-not-be-remembered-answers-nothing, an-answer-for-this-once-asks-nobody-who-they-are
- **SESSAREA-092**: Each of the nine reads looks once at what it names, after the door that belongs to it: the view a person watches, the files they may open, or the record they may read. The answer is what was found, unchanged.
  Required scenarios: each-read-looks-once-at-what-it-names, a-chat-is-read-as-it-is-shown, a-turn-under-way-is-named
- **SESSAREA-093**: A chat that says who it is names the chat that started it and the chats it started only when the caller may read each of them.
  Required scenarios: a-chat-names-only-the-chats-its-reader-may-see
- **SESSAREA-094**: A read that its door shuts out says why, and nothing of the chat is read.
  Required scenarios: a-read-that-is-shut-out-says-why
- **SESSAREA-095**: Where a webhook is in a chat's record is told, with the newest record only when that is asked for, and started over once for the request it was frozen under. A refusal says whether the place may have moved.
  Required scenarios: the-newest-is-looked-up-only-when-asked-for, starting-over-keeps-the-request-it-answers, a-malformed-request-reaches-nothing, a-refusal-says-whether-the-place-may-have-moved
- **SESSAREA-096**: Through a running gateway, a person's app makes a chat, sends a turn and finds its receipt, answers what the agent asked, reads the chat, its earlier part, its transcript and its list, leaves a note, and copies the chat.
  Required scenarios: a-chat-is-talked-in-from-the-app

- **SESSAREA-100**: Nothing outside a project's folder is ever told, and nothing of its `.git`. A path that leaves the folder, by `..`, by being absolute or through a link, is not found. A link is followed as long as what it leads to is inside.
  Required scenarios: path-leaves, history, only-a-folder, link-outside, link-inside, link-round
- **SESSAREA-101**: A folder is listed folders first, then by name whatever the case, over as many answers as it needs. The next answer goes on after the last entry told, also when that entry is gone. What git ignores is left out, unless git tracks it. A folder in no repository is read the same way, by the `.gitignore` files in it. An entry is marked as the changes of the project's folder tell it; a folder is marked when something in it changed, and a deleted file or folder is still listed. An entry carries no mark when the changes can't be read or take over 5 seconds, and when it is past the files those changes are cut at.
  Required scenarios: order, sizes, ignored, tracked-though-ignored, marks-from-changes, goes-on-after, cursor-of-another-folder, ignored-without-a-repository, deleted-folder, too-long-for-one-answer
- **SESSAREA-102**: A search finds a file by its path, or by a line, that holds all of the words. The best names come first, then the lines, and what git ignores is not looked at. Words are never read as a pattern or an option. When a limit cut something, or git took over 10 seconds, the answer says there is more.
  Required scenarios: best-names-first, all-words, long-line, not-ignored, tracked-though-ignored, repository-in-a-folder, ignored-without-a-repository, line-break-in-a-name, not-deleted, no-pattern-no-option, too-many, too-long-for-one-answer
- **SESSAREA-103**: A file is read in ranges, each with the whole size and a version that differs once its size or its time of change does; a file that keeps changing while it is read is unavailable. A file with a zero byte near its start is told without its bytes. What is no file inside the folder is missing.
  Required scenarios: ranges, past-the-end, changed-between, binary, missing
- **SESSAREA-104**: The branch of a project's folder is told with its repository on GitHub: of the branch's own remote, else of `origin`, else of the first remote that is on GitHub. A folder in no repository has neither.
  Required scenarios: each-kind-of-address, not-github, branchs-own-remote, detached, no-repository
- **SESSAREA-105**: The branches of a project's repository are its local ones: the one that is checked out first, then the one with the newest commit. More than 200 are cut, and the answer says so.
  Required scenarios: current-first, newest-next, no-commit-yet, too-many, too-long-for-one-answer, no-repository
- **SESSAREA-106**: The files of a project are told only to who may read the project; to anyone else the project is not found and its folder is not touched. Each refusal has its code and changed nothing. Without git 2.44 or newer, folders are listed and names are searched, with nothing left out as ignored, and branches are unavailable.
  Required scenarios: same-as-the-service, not-theirs, the-projects-own-folder, codes, without-git

## Plan

- `area.rs`: `SessionsArea` puts the area together, for the server and for the
  gateway's own tests. Each hands it a door, the service and the stores.
- `door.rs`: `ChatDoor`. It answers `Opened`, the chat and who acts on it. A
  port that touches a chat takes an `Opened` and nothing else about the caller,
  so skipping the door means making one up by hand. The tests hold that it is asked.
  Two calls about one decision, `explain` and `show_anyway`, name a chat without
  a door (SESSAREA-024), as before they moved.
- `upkeep`: `ChatUpkeep` (rename, archive, delete), `UpkeepArea` with its
  handlers. Further groups follow the same shape: creating, sending, reviewing,
  sharing, moving, ending, reading, tools.
- `conversation_service`: the only folder that knows `ConversationService`. One
  public method of the service per call. What a refusal of it means comes from
  `refused_command::applied`, which the live gateway asks too.
- `running`: `HowItRuns` (model, agent, approval mode, fresh start, sandbox),
  `WaitingTurns` (reorder, remove, close) and the handlers. Its methods list
  their own errors. `from_wire`, generated beside each list, turns the service's
  code into the method's. What any of them may meet while reaching a chat or
  opening its agent is two groups in `method-facts.json`, written once. A test
  holds what the service may meet against the lists. A code it begins to give
  that neither names is answered as unavailable and is in the log.
- `reply_styles`: `ReplyStyleChoices` (read, choose) and its two handlers. They
  touch no chat, so they ask no door. Cedar still decides about a channel inside
  the service.
- `permission_rules`: `KeptRules` (list, revoke) and its two handlers. The
  membership read for the request says whether the policy is asked about an owner
  or a member (`RulePrincipal::current`, which answering a review uses too).
- `voice`: the voice key and the calls (`VoiceCalls`, its provider, vault entry
  and record), moved here whole from nessa-gateway, with the seven handlers in
  `key.rs`, `calls.rs` and `reads.rs`. `CallDoor` says which chats a call may
  read and be about, `WaitingDecisions` what waits and what a read finds, and
  `AutoPickPause` keeps the pause, for the handlers and for the lease sweeper.
- `decisions`: `ChatDecisions` (what a chat asked, holding back a pick; both take
  an `Opened`), `DecisionHistory` (log, overview, a reason) and `DecisionHelper`
  (settings, what it kept back, its notes), with ten handlers.
- `project_rules`: `RulesOfProjects` (read, change) and its two handlers. The
  conversation service asks Cedar about the project, as it does for the log, the
  overview and the helper.
- `projects`: `KeptProjects` (list, icon, settings, home), `MadeProjects`
  (making one), `FolderCopies` (pack, read, seed) and `IssueOrigins` (where a
  project's issues come from), with nine handlers. `making.rs` holds the order of
  making one. Cedar decides inside the service. `refused_channel` in
  nessa-conversation is the one owner of what a refusal is called and whether it
  changed anything; `owners.set`, still in the gateway, asks it too. Whether
  the gateway runs an agent is the service's alone to say.
- `changes`: `ChatChanges` and its four handlers. The service asks Cedar and
  records the decision itself, so there is no door.
- `project_files`: `FilesOfProjects` and its five handlers. Cedar decides inside
  the service with the project's own `channel.read`. `ProjectFiles` in
  nessa-changes puts an answer together and takes the marks from
  `ChangesService`, the one owner of what changed. nessa-changes-git reads the
  folder, with the git it reads changes with. No agent or app of a conversation
  reaches these calls, so they have no story.
- `attachments`: `Uploads` and two handlers. The service asks whether the caller may
  act in the chat, so there is no door. A ticket is the whole authority for a
  piece. The area keeps the uploads in progress, one set for the gateway.
- `sending`: `NewChats` (create, look up, fork, profile), `Turns` (submit, stop,
  look either up), `Notes` and nine handlers. `ReplyTimes` starts the clock for
  the first word. A command takes a `Commanded`: the chat as the door opened it,
  who sent it and what started it.
- `answering`: `Reviews` and `Questions` with five handlers. The policy of
  remembered rules is asked through `KeptRules`.
- `standings.rs`: `Standings`, the one place that reads what a caller is now. The
  permission rules, sending and answering ask it.
- `reading`: `ChatViews`, answered by the gateway because a person's view, the
  list and what a share shows are built there and shared with following a chat,
  and `ChatHistory`, answered by the conversation service, with nine handlers.
  `bounds.rs` reads the two ends of an earlier part.
- `webhook_places`: `WebhookPlaces`, answered by the gateway, which holds the
  webhook runtime and its credentials, and two handlers.
- `room.rs` cuts a list to what one frame holds. It weighs each row once, so an
  answer costs O(rows).
- `contract_tests` and `stand_ins`, behind `contract-tests`, as in
  [shared port tests](../../../docs/design/port-tests.md). The stand-ins keep no
  time, know one agent, and look neither at the length nor the characters of a
  text nor at where a rule says it comes from. Those checks, how long a reason
  is taken and which models an agent has are held by the conversation service's
  own tests.
- One call is one question to the door and one to the port, O(1) here.

- The real door is `product/chat_access.rs` in nessa-gateway. These methods are
  the owner's, so it refuses whoever came in through a grant or a share, except
  for the two that `shared_use` in `read_access.rs` lists: reading what a chat
  asked and holding back a pick. Those are done as the chat's owner. A live chat is
  asked for as `Act` whatever the handler named, a deleted one as what it named.
  `composition/sessions_area.rs` in nessa-server puts the area together. A gateway
  without conversations gets the same area over `NoConversations`.
- `product/call_access.rs` beside it answers `CallDoor`: reading a chat, and
  starting one by voice, are still the gateway's questions to Cedar.
- `product/chat_views.rs` and `product/webhook_places.rs` beside it answer
  `ChatViews` and `WebhookPlaces`.
- Four chat methods are still answered by the socket itself: the ones that
  follow a chat. So are the five that read saved records and the catalogue
  (`sessions.getRecordsHead` and `recordsPage`, `sessions.getCatalogHead`,
  `catalogueManifest` and `catalogueResolve`). Those five hold their place in the
  source until the answer has left the socket, and write a size-capped answer
  straight to text. A handler that gives back an answer can do neither, and no
  other method needs it. Their errors are listed like every other method's, so a
  caller sees no difference.

## What changes for a person

- A gateway without conversations refuses a malformed request as such, before it
  says that it has none.
- A gateway without voice does the same for a voice request whose params don't
  have the shape of the schema: they are refused as such, before it says that
  there is no voice. `voice.getStatus` and
  `voice.deleteKey` take params left out or null as none, like every method that
  has none.
- `decisions.listSettled`, `decisions.getOverview`, `decisions.getHelper`,
  `decisions.getHelperQueue`, `sessions.list` and `sessions.listAll` need no
  params, so they take null as none too. Before,
  each refused it.
- A refused `decisions.setAutoPick`, `decisions.explain`, `decisions.setHelper`,
  `decisions.showAnyway`, `decisions.deleteHelperNote` or `projects.changeRule` now says that
  nothing happened where that is certain. Before, each said "unknown".
- A refused project, change or upload method now says that nothing happened where
  that is certain. Before, each change said "unknown".
- Making a project again for a request that was kept is answered with that project
  even when its agent is no longer known here. Before, the unknown agent was
  refused first.
- What git said about a refused `changes.*` call comes in the error's details
  (`message`) beside the code. Before, it was the error's own message. The Changes
  view reads it there. A request that is refused as invalid no longer says which
  part was.
- The fifteen methods are answered within a time limit. It is the ordinary 25
  seconds, except `projects.create` 90, `projects.packFolder` and
  `projects.writeFolderPack` 120, `changes.*` and `attachments.beginUpload` 60, and
  `attachments.writeUpload` 180. A change that is waited for no longer still finishes.
- A chat, a copy, a note and a stop are answered within the time an agent may
  take to start, and the reads and the other new methods here within the ordinary
  25 seconds. Before, they had no limit of the gateway's own. Work that is waited
  for no longer still finishes.
- A refused `sessions.setProfile` and `sessions.resetWebhookCursor` now say
  that nothing happened where that is certain. Before, each said "unknown".
- `sessions.getWebhookCursor` with `includeSourceHead` that takes too long is
  refused as every other late method is. Before, it said `read_timeout`.
- What the way in changes for every method is in
  [its own list](gateway-call.md#what-changes-for-a-person).
- Everything else answers as before, with the same codes. A reply style sent
  with `projectId` or `text` as null is still refused, now by the params
  themselves (`x-refuses-null` in the schema).

## Checks

| Rule | Check |
| --- | --- |
| SESSAREA-001, 002, 005 | `crates/nessa-gateway-sessions/tests/upkeep.rs`, tests named `spec_sessarea_<number>_<scenario>` |
| SESSAREA-003 | the same file for the handlers, `tests/upkeep_contract.rs` and `src/conversation_service/upkeep.rs` for the service |
| SESSAREA-004 | `tests/upkeep_contract.rs` |
| SESSAREA-006 | `tests/reply_styles_contract.rs` |
| SESSAREA-007 to 009 | `tests/reply_styles.rs` |
| SESSAREA-010, 011 | `tests/permission_rules.rs` |
| SESSAREA-012 | `tests/upkeep.rs`, `tests/reply_styles.rs`, `tests/permission_rules.rs`, `tests/voice.rs`, `tests/decisions.rs`, `tests/project_rules.rs`, `tests/running.rs`, `tests/projects.rs`, `tests/changes.rs`, `tests/uploads.rs`, `tests/sending.rs`, `tests/answering.rs`, `tests/reading.rs` |
| SESSAREA-013 | `tests/upkeep_contract.rs` |
| SESSAREA-015 | `tests/deletion_deadline.rs`, against `protocol/defaults/agent-startup-budgets.json`; the limit is the method's own (CONTRACT-022) |
| SESSAREA-014 | `verification/eval/turns/stories/sessarea-a-chat-from-name-to-deletion.ts` |
| SESSAREA-016 | `crates/nessa-conversation/tests/conversation/refused_command.rs`, `mutation_commands.rs`, `handoffs.rs`, `crates/nessa-gateway/tests/conversation/gateway_refusals.rs`, `crates/nessa-gateway/src/product/refusals.rs` |
| SESSAREA-017 to 021 | `tests/voice.rs`, `tests/voice_pause.rs`; the door behind them in `crates/nessa-gateway/tests/product/socket/voice.rs` |
| SESSAREA-022 | `tests/decisions_contract.rs` |
| SESSAREA-023 | `verification/eval/turns/stories/sessarea-a-voice-call-from-key-to-end.ts` |
| SESSAREA-024 | `tests/decisions.rs`; the door behind it in `crates/nessa-gateway/tests/product/socket/subscriptions/guests.rs` |
| SESSAREA-025, 027 | `tests/decision_book_contract.rs`, `tests/decisions.rs` |
| SESSAREA-026 | `tests/decisions.rs`, `tests/project_rules.rs`, `crates/nessa-conversation/tests/conversation/project_rules.rs` |
| SESSAREA-028 | `tests/project_rules_contract.rs`, `tests/project_rules.rs` |
| SESSAREA-029 | `src/decisions/fit_tests.rs`, `tests/fit/project_rules.rs` |
| SESSAREA-030 | `verification/eval/turns/stories/sessarea-decisions-from-waiting-to-the-log.ts` |
| SESSAREA-031 | `tests/running_contract.rs` |
| SESSAREA-032, 033, 035 | `tests/running.rs` |
| SESSAREA-034 | `verification/eval/turns/stories/sessarea-a-chat-is-run-from-the-app.ts` |
| SESSAREA-060 | `src/projects/answers_tests.rs`, `src/projects/fit_tests.rs`, `tests/projects.rs` |
| SESSAREA-061 | `tests/projects_and_changes_contract.rs`, `tests/issue_origins_contract.rs`, `tests/projects.rs`, `src/projects/request_tests.rs` |
| SESSAREA-062 | `tests/projects.rs`, `src/projects/request_tests.rs`, `crates/nessa-conversation/tests/conversation/refused_channel.rs` |
| SESSAREA-063, 065 | `src/conversation_service/projects.rs`, `tests/projects.rs`, `tests/projects_and_changes_contract.rs`, `src/projects/request_tests.rs` |
| SESSAREA-064 | `src/projects/icon.rs`, `tests/projects.rs`, `tests/projects_and_changes_contract.rs` |
| SESSAREA-066, 067 | `tests/changes.rs`, `tests/projects_and_changes_contract.rs` |
| SESSAREA-068, 069 | `tests/uploads.rs`, `tests/uploads_contract.rs`, `src/attachments/answers_tests.rs`; whose chat it is, in `crates/nessa-gateway/tests/attachments/gateway.rs` |
| SESSAREA-070 | `verification/eval/turns/stories/sessarea-a-project-its-change-and-a-picture.ts` |
| SESSAREA-080, 085 | `tests/sending_and_answering_contract.rs` |
| SESSAREA-081 to 084 | `tests/sending.rs` |
| SESSAREA-086 to 088 | `tests/sending.rs`, `tests/answering.rs`, `tests/reading.rs`, `src/conversation_service/mod.rs`; the door behind them in `crates/nessa-gateway/tests/product/chat_access.rs` |
| SESSAREA-089 | `src/reading/bounds.rs` |
| SESSAREA-090, 091 | `tests/answering.rs` |
| SESSAREA-092 to 094 | `tests/reading.rs` |
| SESSAREA-095 | `tests/webhook_places.rs`; the work behind it in `crates/nessa-server/tests/webhooks/infrastructure/product_delivery` |
| SESSAREA-096 | `verification/eval/turns/stories/sessarea-a-chat-is-talked-in-from-the-app.ts` |
| SESSAREA-100 | `crates/nessa-changes/tests/domain/project_folder.rs`, `crates/nessa-changes-git/tests/project_folder.rs` |
| SESSAREA-101 to 103 | the same two, `crates/nessa-gateway-project-files/src/fit_tests.rs`, `crates/nessa-gateway-project-files/tests/project_files.rs` |
| SESSAREA-104, 105 | the same two, `crates/nessa-gateway-project-files/tests/project_files.rs`, `crates/nessa-gateway-project-files/src/fit_tests.rs` |
| SESSAREA-106 | `tests/projects_and_changes_contract.rs`, `crates/nessa-gateway-project-files/tests/project_files.rs`, `crates/nessa-changes-git/tests/project_folder.rs` |

## Adversarial review

An authority review and an adversarial review, 2026-12-23, found no case where
"nothing happened" is said falsely. They found that a deletion whose first write
is not answered had no test, that no test showed work being done as the person
the door names, a second word for an action the policy already names, and two
sentences here that claimed too much. All are fixed.

Before the area was connected, an authority review and an adversarial review of the whole change found that a deletion was cut off after two minutes although one may take almost four, that a gateway without conversations called a refused reply style unknown, that the gateway's tests put the area together with their own copy of the server's code, that who counts as an owner was decided in two places, and that no test held the refusal for another gateway's copy. All are fixed, and each has a test.
