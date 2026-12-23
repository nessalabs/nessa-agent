---
id: gateway-admission-answers
title: Answer a store outage as a wait, not a sign-out
kind: statechart
status: implemented
parent: gateway
summary: When the session store or Cedar cannot answer now, every admission
  answers temporarily_unavailable, which windows and subscriptions wait out;
  only a standing refusal answers unauthorized. One classifier,
  AccessError::refusal, decides which is which.
sourceRevision: "6c8d311f2396da86aee1edb60705f4e12b32b28c"
sources:
  - crates/nessa-auth/src/application/ports.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-gateway/src/product/socket/standing.rs
  - crates/nessa-gateway/src/product/socket/writer.rs
  - crates/nessa-gateway/src/product/pairing.rs
  - crates/nessa-gateway/src/product/session_refresh.rs
  - crates/nessa-auth/src/adapters/cedar/evaluator.rs
  - docs/state/tla/services/gateway/AdmissionAnswers.tla
model:
  spec: tla/services/gateway/AdmissionAnswers.tla
  config: tla/services/gateway/AdmissionAnswers.cfg
  steps:
    StoreFails: The session store or Cedar stops answering, or holds an older
      revision than the session was checked at.
    StoreRecovers: The store answers again.
    Revoke: The credential is revoked.
    Ask: A window's request or a subscription is admitted, and does what its answer
      code says.
diagramLinks: {}
modelCheck:
  sourceRevision: "6c8d311f2396da86aee1edb60705f4e12b32b28c"
  checker: tlc-1.7.4
  date: 2026-12-17T21:30:07.177Z
  config: tla/services/gateway/AdmissionAnswers.cfg
  modelDigest: 8de31eb0f91000915a3c50666608a5594b3b9d10f3d9a6069631ebd3479570ca
  states: 75
  held:
    - TypeOK
    - NoFalseSignOut
    - SurfacesAgree
    - WaitsOnlyForTheStore
  broke: []
  unchecked: []
---
# Answer a store outage as a wait, not a sign-out

Every request and every subscription read is admitted against the session as
it stands now (`current_identity`) and then against Cedar (`admit_grant`).
Either can fail in two different ways:

- the authority could not answer now: the store is down or timed out
  (`AccessError::Unavailable`), or it holds an older revision than the
  session was already checked at (`StaleRevision`);
- the caller was refused: an invalid, revoked, expired or mismatched
  credential, an inactive membership, or a policy denial.

The first passes when asked again; the second stands until something about
the caller changes. `AccessError::refusal` is the one place that says which:
it answers `None` for the first and an `AccessRefusal` for the second. Every
reader that splits them asks it: admission, the close reason of a live
connection, passive and live record reads, browser-session removal and the
browser login and check pages, group owners, the session journal, the pairing refusal
table, phone recurrence, project, provider, budget and share admission,
webhook admission and registration, Nessa Cloud webhook turns and external
events. Readers that pick out one refusal for its own meaning (a policy
denial that means "no reach", say) still match that variant, and pass every
other error on. A reader that needs finer
answers matches on `AccessRefusal`, so it cannot put a passing failure on the
refused side by itself.

`admission_code` turns that into the wire: `temporarily_unavailable` for a
passing failure and `unauthorized` for a refusal. `forbidden` is a policy
decision that refused the action, not an error.

A live connection also rechecks its own standing, which reads the store and asks
Cedar. When that recheck cannot be answered, the connection closes with
`temporary_unavailable`, marked retryable. The window connects again with the
same credential, so a request during an outage sees either that close or the
`temporarily_unavailable` answer. Both mean wait.

```mermaid
stateDiagram-v2
    [*] --> Live
    Live --> Waiting: admission answered temporarily_unavailable (store or Cedar could not answer now)
    Waiting --> Live: asked again and admitted
    Waiting --> Waiting: asked again, store still down
    Live --> SignedOut: admission answered unauthorized (credential refused)
    Waiting --> SignedOut: asked again, store back, credential refused
    SignedOut --> [*]
```

## What each surface does with the answer

The desktop treats `unauthorized` as an authentication failure and signs the
window out. Subscriptions (`subscription::target`, `subscription::events`) and
the owner's `pairing.waiting` forwarder retry only `temporarily_unavailable`,
with a growing wait ([pairing waiting](pairing-waiting.md)). Before #2295 a
store that could not answer was answered `unauthorized` at request time, so a
store hiccup looked like a sign-out and a phone's pairing stream ended. The
handshake, `session.refresh` and the passive read path already answered a wait;
they now ask the same classifier.

A store that is down hides whether the credential is still good, so admission
asks the store first and answers a wait; a revoked credential is answered
`unauthorized` on the first ask after the store is back.

`AccessError::Unsupported` ("this adapter cannot do this") is gone: no adapter
made it, and the readers disagreed about it, some waiting forever and some
signing out.

## Model

`AdmissionAnswers.tla` has two surfaces, a request and a subscription, that
read the same session while the store fails, recovers and the credential may
be revoked. It checks that a surface signs out only for a credential that
really was refused (`NoFalseSignOut`), that two surfaces that met the same
error did the same thing (`SurfacesAgree`), and that a surface waits only
after an authority that could not answer (`WaitsOnlyForTheStore`). Two
negative controls break them: answering a store outage `unauthorized`, as
before #2295, and a second classifier on one surface that counts only
`Unavailable` as passing, as the Nessa Cloud webhook turn admitter, external
events and the browser login page did.

A waiting surface asks again without limit in the model; the code backs off
and gives up after a bounded number of tries, which changes none of the
three rules.

The model does not carry request versions: admission is answered on the
request it admits, so no answer can arrive for an older ask.

## Evidence

`spec_ndev_063_the_classifier_splits_every_access_error` (nessa-auth
`ports.rs`); `spec_ndev_062_a_store_outage_is_answered_as_a_wait`,
`spec_ndev_062_a_policy_outage_is_answered_as_a_wait`,
`spec_ndev_062_a_browser_session_store_outage_is_answered_as_a_wait`,
`spec_ndev_062_a_phone_check_that_could_not_be_verified_stays_a_wait_in_record_reads`,
`check_preserves_session_on_unavailable_and_reclaims_confirmed_invalid`,
`spec_ndev_062_a_refused_credential_is_answered_unauthorized` and
`spec_ndev_063_every_admission_code_comes_from_the_one_classifier` (gateway
`socket.rs`); and the eval story
`verification/eval/desktop/stories/admission-store-outage.ts`, which turns
the eval binary's `policy-unavailable` and `access-unavailable` flags on
and off and fails when a Cedar outage is answered `unauthorized`; and
`admission-store-outage-window.ts`, which holds a store outage under the
desktop window and checks that the window stays signed in, offers Send again
for the message it could not send, and answers it once the store is back. The
window restores its sign-in over `/browser/session`, which answered a store
outage 503 before this change too, so that story guards the person's outcome
and the client story is the one that tells the two wire answers apart. All in
[the feature file](../../../../design/features/gateway/nessa-cloud-devices.md)
as NDEV-062.
