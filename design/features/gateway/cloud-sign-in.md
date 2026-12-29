# Signed in to Nessa Cloud, and everything that works under it

## User intent

I sign in to Nessa Cloud and the app works for me: copies, pages, documents,
webhooks. When I sign out, or somebody else signs in here, nothing of that goes on
and nobody sees anything of mine.

[Signing in](../desktop/nessa-cloud-sign-in.md) says how a sign-in starts and
ends. This page says what everything that works under one may count on. The
order of a sign-out and its model are in
[Sign out of Nessa Cloud while work is under way](../../../docs/state/services/gateway/sign-in-door.md).

## Requirements

- **CSIGN-001**: Everything is done for the person who is signed in now and for the vault as it was opened. A list that had to wait is refused when someone else is signed in by then. A sign-in or sign-out counts from the moment it is stored, also when its history could not be written.
  Required scenarios: no-list-is-given-after-signing-out-while-names-were-read, a-sign-out-whose-history-failed-still-ends-the-answers
- **CSIGN-002** [model]: Work for the signed-in person holds a pass for that one sign-in, from before its first write until its last. Signing out, or signing in over a sign-in, first gives no new pass, then waits up to 10 seconds for the work that holds one, tells the rest to stop, and only then takes the sign-in away. Signing out also cleans up in the cloud before that. When it can't be taken away, the person stays signed in with a new pass. A pass from before never counts again, also when the same person comes back. A change that is refused because it came while somebody was leaving is on record with the account it was asked for.
  Model rules: gateway-sign-in-door#NothingChangedForAnother, gateway-sign-in-door#HeldSignInStays, gateway-sign-in-door#NoPassWhileItEnds, gateway-sign-in-door#ThePassIsForWhoIsSignedIn, gateway-sign-in-door#SignOutEnds
  Required scenarios: nothing-begins-once-signing-out-has, a-sign-in-read-before-signing-out-gives-no-pass-during-it, a-sign-in-read-before-signing-out-is-forgotten-after-it, signing-out-frees-who-waits-to-read-the-sign-in, a-sign-out-that-failed-gives-a-new-pass, signing-out-waits-for-work-that-had-begun, work-that-takes-too-long-is-stopped, work-that-never-stops-does-not-keep-anybody-signed-in, who-lets-go-late-does-not-let-go-for-the-next-person, signing-in-over-a-sign-in-ends-it-first, leaving-at-any-step-of-a-look-at-the-account-shows-nothing-later, leaving-at-any-step-of-a-change-ends-it, what-is-asked-while-somebody-leaves-is-refused-and-on-record
  Proof: `proof_csign_002`
- **CSIGN-003**: Copies, shared documents, publishing, building together, usage, the device list, phone introductions, chats handed to people and web hooks read the sign-in through its pass. There is no other way to read it: `account_access` and `current_connection` are closed to everything outside `nessa_cloud/application`, so the compiler refuses it. Once signing out has begun none of them begins anything new for that sign-in, what the service has already done is still kept and recorded, and the stream of web hooks closes.
  Required scenarios: nothing-is-listed-once-signing-out-has-begun, no-phone-is-introduced-once-signing-out-has-begun, web-hooks-stop-once-signing-out-has-begun, signing-out-with-a-turn-under-way-saves-nothing-after-it, waiting-for-a-ring-never-holds-up-signing-out, signing-out-at-every-step-leaves-both-sides-agreeing

## Decisions

- **One door.** `SignedIn` in `nessa-account-sign-in` is the one place that says
  whether a sign-in still counts. Nobody compares accounts on their own.
- **A pass, not an account.** The same person can sign out and in again. Work of the
  first sign-in must not go on under the second, so a pass has a number that is
  used once.

## Bounds

Getting or giving back a pass is O(1). Signing out waits at most 12 seconds for
the `n` pieces of work that hold one, and tells each once.

## Verification

- `crates/nessa-account-sign-in-core`: the door, with Kani proofs.
- `crates/nessa-account-sign-in/tests/signing_out.rs`: CSIGN-002.
- `crates/nessa-gateway-cloud/tests/methods/computer/devices.rs`: CSIGN-001 and CSIGN-002.
- `crates/nessa-gateway-cloud/tests/nessa_cloud/`: CSIGN-002 and CSIGN-003.
- `node scripts/state-docs/probe-models.mjs --page=gateway-sign-in-door`.
