# The client's groups

## User intent

Saurav (2026-12-23, SDK build): the client API is what our own apps and
plugins build on, so it has to be simple to read and hard to use wrongly, and a
change must touch little.

A person writing an app looks for the topic, then the action:
`client.sessions.send({ ... })`. Every call has the same form, one object of
parameters and then options, and they never have to learn a second way.

Sources:

- [Calls through the client](calls.md) owns what happens to a call after it is
  made: repeats, time limits and errors.
- [Names in the product API](../gateway/product-names.md) owns which group and
  action a method has.
- Issue: https://github.com/nessalabs/nessa-agent/issues/2634

## Decisions

- The groups are generated from `protocol/product/names.json` and the manifest.
  Nobody writes 445 calls by hand, so none can be forgotten or misspelt.
- Groups and actions have their new names now. Parameters, answers and error
  codes keep the contract's names of today, because translating them at run time
  would be a second contract. The rename changes those for everyone at once.
- `connect(options)` answers with the groups, `files` and the connection's own
  state, and nothing else. New code uses only that.
- `NessaClient.connect` answers with today's class, which carries the same groups
  at `calls`. They share one connection, so a screen can move by itself. The
  class goes when the last screen has moved. Nothing new may use it.
- What the schema cannot say about an answer is one table by method,
  `protocol/answer-rules.ts`: fields that must agree, and fields that must be the
  ones that were asked for. The groups and today's class read every answer
  through it, so a screen that moves keeps the checks it had. That the answer is
  for this request is checked for every method, from the request ID alone.
- Putting together what comes in parts (a list's pages, a file's pieces) is not in
  that table. It belongs to the caller that asks for the parts.
- Following a thing and signing the connection in are in no group. Following
  gets its own form ([following](../gateway/following.md)), and the entrance
  signs in.
- A plugin's page has the groups at `nessa.client`, the name in
  [the names](../gateway/product-names.md), made from the table of the methods a
  plugin may ask for. The page has no other client.
- Four methods declare no result in the manifest, `server.health` among them, so
  their answers are `unknown` here. Naming the results is the contract's part.
- How long a method may take comes from the contract's table
  ([CONTRACT-022](../gateway/method-contract.md)), read in
  `domain/method-waits.ts`. The class of today and the groups both read it, and so
  does opening a subscription.
- Whether `conversation.send` has to start a workspace first is not in its
  parameters, so its wait is always the long one. A caller who knows that no
  workspace has to start can pass a shorter `timeoutMs`; the class of today does.
- What travels as bytes stands beside the groups at `client.files`. Sending a
  file and fetching an app's page go over HTTP and are no methods of the contract.
  Reading a held file is `artifacts.read` once per range, put together and checked
  against its digest here, because every reader needs exactly that. They end with
  the same two errors as a call. A feature takes only the ones it uses, as a port
  of its own, and turns the errors into its own words.
- What a chat needs besides single calls stands at `client.chat`: sending one prepared
  message, reading a review or a question that comes in ranges, answering what was
  captured from a view, and the calls a person repeats under one request ID. The
  panel and the desktop window need exactly the same, so neither builds its own. A
  call that needs none of this, such as stopping a turn, stays in its group.
- `client.chat` keeps one memory of tries that may have happened
  ([CALL-011](calls.md)), so it is made once for each client. The class of today has another
  memory, so a window moves its sending and its sending again together. It is on the class of
  today only: `connect` gets it when our own windows connect with that.
- The upload route does not say whether anything was stored, so a refused upload
  says `applied: "unknown"` until it does. The one refusal that leaves the ticket
  unspent is `temporarily_unavailable`.
- A plugin's page has `upload` and `read` of the same `files`. It sends a file in
  pieces over its session, because it has no network.

## Observations and assumptions

- The gateway decides who may call what. A group that has a call says nothing
  about whether this caller may use it.
- A plugin may reach the methods whose manifest row names a right.
- This piece holds no state. The state of a call is in
  [its own model](../../../docs/state/services/client/call.md), so there is no new model here.

## Requirements

- **GROUPS-001**: Every method of the contract is one call of one group, or is listed as internal with what uses it. No two methods share a call.
  Required scenarios: every-method-once, clash-refused, right-needs-a-group
- **GROUPS-002**: A call sends its own method with exactly the parameters it was given, once, and passes the options on unread.
  Required scenarios: sends-its-method, no-parameters, cannot-be-changed
- **GROUPS-003**: A wrong group, action or field does not compile, and neither does a request ID where the contract has none.
  Required scenarios: wrong-call
- **GROUPS-004**: A call waits as long as its method may take, unless the caller names a time limit. The client's own configured time limit can raise that and never lower it.
  Required scenarios: waits-for-the-method, caller-decides, configured-longer
- **GROUPS-005**: `connect` and the class of today reach the gateway over one connection each, and closing ends the groups' calls too.
  Required scenarios: groups-over-the-connection, class-and-groups-share, a-program-runs-a-chat
- **GROUPS-006**: A plugin's page has exactly the calls whose method a plugin may ask for, under the same names as everywhere. Another call does not compile there and is not there at run time.
  Required scenarios: exactly-the-plugin-list, wrong-plugin-call
- **GROUPS-007**: An answer that breaks its method's rule, or names a request id other than the one sent, never reaches the caller. A method's rule says which fields must agree with each other and which must be the ones asked for; a method without a rule is held to its schema and request id alone. The call ends as an answer that cannot be read, and it is reported once by method and what is wrong, never with what it held. A reader that turns an answer into bytes reads it through the same rule function, so the rule still has one owner.
  Required scenarios: answer-as-sent, fields-that-disagree, another-request, every-rule-shown, as-it-was-sent, class-and-groups-share
- **GROUPS-008**: A test's client sends, checks, reads and refuses as the real one does on a connection that comes back at once. It takes no answer the contract does not allow, and says which call it was not told to answer. Only tests import it (CALL-010).
  Required scenarios: as-the-real-one, answers-the-contract
- **GROUPS-009**: `files` hands a file or an app's page over only when it is the one named, by size and SHA-256. An upload and a page are asked for once, on the gateway the client is connected to now, and end at their time limit or when the caller leaves. A range of a held file that is refused as busy is asked again after 250, 500 and 1000 ms, and any other end of a range ends the read. Every end is an answer, a `Refusal` or a `CallFailed`. Bad arguments are refused before anything is sent.
  Required scenarios: upload-ends-once, refused-before-sending, app-page-as-described, held-file-as-named, busy-range-asked-again, on-the-gateway-of-now
- **GROUPS-010**: `chat` sends a message exactly as it was prepared, under the IDs it was prepared with, and takes no copy of one. It hands over a review or a question only when all of it was read and it is the one asked for. An answer names the review or question it was captured from and a choice that was offered, or nothing is sent. Whether a refused answer was taken is what the gateway says of the review, and nothing else. Every end is an answer, a `Refusal` or a `CallFailed`; a prepared message, a captured target, an offered choice or a key that is not one is a `TypeError`. What else a call is given is the gateway's to refuse. A send waits the long time only when a workspace has to start, and otherwise the connection's own. A call whose caller left is not sent again.
  Required scenarios: message-as-prepared, shown-whole, answer-as-captured, review-still-waiting, lets-go-with-the-caller

## How a screen uses the calls

- A feature's adapter asks for the groups it uses and no more, such as
  `Pick<ClientGroups, "sharing">`. Composition hands it `calls` of the connected
  client (`callsOf` in `src/desktop/dependencies.ts`).
- The adapter turns answers and refusals into the feature's own words, in
  `model/**`. A view knows those words and no error class of the client. `src/desktop/shares/model/share-refusal.ts`
  is the example.
- Connection state and events stay on today's class until following moves.
- A test of an adapter answers methods with `answeringClient` from
  `@nessa/client/testing`.
- What a call does when the connection drops is in [calls](calls.md): a read that
  was in flight can now answer up to its time limit later, so a view that reads
  again and again takes answers in the order it asked.

## Plan

- [x] `table` The generated table and its checks.
- [x] `groups` The calls, their types and their waits.
- [x] `connect` `connect` in both entrances, and `calls` on today's class.
- [x] `answers` (piece D) The rules for answers, in one table for both.
- [x] `plugins` A plugin's page and its type get the calls a plugin may make.
- [x] `examples` The programs outside Nessa use only the groups.
- [x] `switch` The groups become `nessa.client` and the plugins move to them. The
  Experiments app is built in another repository against today's page client, so
  it is rebuilt in the same step.
- [x] `files` (piece D) What travels as bytes, at `client.files`.
- [x] `chat` (piece D) What a chat needs besides single calls, at `client.chat`. The
  class of today uses the same parts.
- [ ] `screens` (piece D) Our own screens move, and the class goes. Moved:
  shares, devices, installed apps, settings (webhooks go with their folder's rewrite),
  the workspace's channels, artifacts, outputs, changes, terminals and decisions, issues,
  installed apps' windows, the conversation panel and the check that opens a session. Outside
  `src/desktop`, only connecting and following are still on the class.

## Verification

- `node --test scripts/product-protocol/method-groups.test.mjs`
- `node scripts/generate-product-protocol.mjs --check`
- `pnpm client:typecheck`, for GROUPS-003 and GROUPS-006
- `pnpm client:test`
- `pnpm eval --only GROUPS-005`
