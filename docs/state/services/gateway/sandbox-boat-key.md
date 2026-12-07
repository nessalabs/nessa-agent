---
id: gateway-sandbox-boat-key
title: "One instance key at Boat: the Idempotency-Key makes one sandbox, and a
  label retires it before it is deleted"
kind: statechart
status: implemented
parent: gateway
summary: "The Boat adapter sends key.name() as the Idempotency-Key of every
  create for a key, so Boat itself answers a repeated create with the sandbox it
  already made. A deleted Boat sandbox leaves the listing, so a destroy first
  labels every sandbox of the key nessa_retired and only then deletes it; a
  create that Boat answers with a retired or deleted sandbox answers retired."
sources:
  - docs/state/tla/services/gateway/SandboxBoatKey.tla
  - crates/nessa-sandbox/src/infrastructure/boat.rs
  - crates/nessa-sandbox/src/infrastructure/boat/fake.rs
  - crates/nessa-sandbox/src/infrastructure/tagged.rs
  - crates/nessa-sandbox/src/infrastructure/boot_environment.rs
  - crates/nessa-sandbox/src/infrastructure/runner_upload.rs
  - crates/nessa-sandbox/tests/boat.rs
  - verification/desktop/scripts/stress-steps/sandboxBoat.mjs
  - verification/desktop/scripts/lib/sandbox-cloud-play.mjs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxBoatKey.tla
  config: tla/services/gateway/SandboxBoatKey.cfg
  steps:
    Begin: "The controller asks the adapter to create the instance key."
    Appear: "Boat's label listing catches up with a sandbox it made."
    Forget: "A day passes and Boat forgets the Idempotency-Key."
    Lookup: "The adapter lists the key's sandboxes by the label nessa_key: a
      retiring one answers retired, a live one is the answer."
    Post: "The adapter sends the create with the Idempotency-Key key.name(): Boat
      makes the sandbox, answers the one it made before, or the adapter reads
      another body's answer as refused; the answer may be lost."
    Retire: "The controller destroys the key: the adapter labels every sandbox it
      lists nessa_retired and asks Boat to delete it."
    Delete: "Boat completes the deletion of a retired sandbox, which leaves the
      listing."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T03:33:59.336Z
  config: tla/services/gateway/SandboxBoatKey.cfg
  modelDigest: e891d4a33c2aa0c00bebc7e81c7e3f4c65ddf62fb088e4f901cd8b419acb8c5c
  states: 664
  held:
    - TypeOK
    - AtMostOneLive
    - AnswersAgree
    - NoDeadAnswer
    - NoCreateAfterRetire
    - RetiredAnswered
    - Witness
  broke: []
  unchecked: []
---
# One instance key at Boat

A team gateway can run each team chat's sandbox as one Boat sandbox instead
of an EC2 instance. The sandbox controller names every instance by its key
`{sandbox}-{inc8}-g{gen}` and asks the provider for it again whenever an
answer was lost. Boat's create takes an `Idempotency-Key` header, which Boat
keeps for 24 hours; the adapter always sends `key.name()`. Boat then answers
a second create with the same key with the sandbox the first one made, in
whatever state it is now. That answer is the one guarantee of a single
sandbox per key; the adapter never decides it from a listing.

Two facts make Boat different from EC2
([sandbox-ec2-key.md](sandbox-ec2-key.md)). A deleted Boat sandbox leaves the
listing once its deletion completes, so a listing cannot show that a key was
destroyed. And Boat does not promise to refuse a repeated key whose body
differs, so the adapter treats an answer to another body as a refusal and
reads the key again, the way the EC2 adapter reads a parameter mismatch.

```mermaid
stateDiagram-v2
    [*] --> Lookup: create(key)
    Lookup --> Retired: a sandbox labelled nessa_retired carries the key
    Lookup --> Answered: a live sandbox carries the key
    Lookup --> Post: none listed
    Post --> Answered: Boat made the sandbox
    Post --> Answered: Boat answers the sandbox it made before
    Post --> Retired: Boat answers a sandbox that is retired or deleted
    Post --> Lookup: Boat refused the body under the key (the listing has not caught up)
    Post --> Unavailable: still refused after the retries
    Post --> Uncertain: the answer was lost (the sandbox may exist)
    Retired --> [*]
    Answered --> [*]
    Uncertain --> [*]
    Unavailable --> [*]
```

## The adapter

`BoatSandboxProvider` (`crates/nessa-sandbox/src/infrastructure/boat.rs`)
calls Boat through `boat_client`, the Boat client the desktop's Cloud Boxes
already use (`nessalabs/boat-client-rs`, vendored by `workspace-sdk`). It
signs in with one organization-held Boat API key that the gateway keeps
sealed in its secrets store and reads through the `BoatKeys` port on every
call, so a rotated key is used without a restart. `FakeBoat` (`boat/fake.rs`)
is an HTTP server that speaks the same API, refuses what Boat refuses and
keeps Boat's Idempotency-Key and label rules; the provider contract,
`tests/boat.rs` and the stress step `sandboxBoat` (fixture `boatHost`,
`local_sandbox_host --fake boat`) run the real adapter against it. The pieces
every tagged cloud adapter shares (the labels-match-the-key check, reading a
key's listing as nothing, retired or the oldest live instance, and an error
after a change took effect) live once in `infrastructure/tagged.rs`; the boot
file format in `infrastructure/boot_environment.rs` and the snapshot through
the runner in `infrastructure/runner_upload.rs`. The EC2 and Fly adapters use
the same modules.

- **Labels are written with the sandbox.** The create carries the labels of
  `labels.rs` (seven of Boat's twenty) and the name `key.name()` in the same
  call, so no sandbox exists without the key it belongs to. Every other call
  finds the key's sandboxes by the label `nessa_key`, and the deployment's by
  `nessa_deployment`.
- **A destroy labels before it deletes.** It sets `nessa_retired` on every
  listed sandbox of the key, then deletes each. A retiring sandbox still
  lists, and reads as `Gone`, until Boat completes its deletion. The destroy
  answers `Confirmed` only when every deletion operation completed.
- **The sandbox Boat answers is read before it is believed.** A repeated
  create answers the sandbox of the first, whatever happened to it since. One
  labelled retired, or one Boat no longer has, means the key was destroyed,
  so the create answers `KeyRetired`.
- **Boat's states read as the port's.** `init`, `provisioning`,
  `provisioned`, `cloning` are Starting; `ready`, `idle`, `running` Running;
  `archiving` Stopping; `archived`, `error`, `cancelled` Stopped; a sandbox
  labelled `nessa_retired` is Gone whatever its state.
- **Every spec field reaches the sandbox, or the create is refused.** The
  image is the Boat named snapshot `nessa-sbx-<digest>` that
  `deploy/boat/build-image.sh` makes from the sandbox image; none is
  `ImageNotAdmitted`. The size is looked up in a table of Boat machine
  types; a size not in it, or a disk above the configured largest, is
  `SizeNotOffered` (Boat sizes the disk itself; the spec label holds the
  asked size). The egress rules reach the runner, which enforces them inside
  the sandbox as on EC2 (`EgressEnforcement::InsideOnly`). Boat's network
  policy as a second, outside layer waits for the live run (#1859), because
  the runner's own dial to the leader must be allowed through it.
- **The boot environment is one file, never Boat's `env`.** Boat applies a
  sandbox's `env` to every command run in it. The adapter instead writes the
  runner's environment, secrets included, as one `export NAME='value'` file in
  the create's `files` (the format `boot_environment.rs` owns), and the image's boot
  unit moves it root-only on first boot, before the runner starts any turn.
  Secret values appear in no label, no answer and no log line.
- **A start resumes, a stop archives.** Boat keeps the disk across a stop, so
  a woken sandbox keeps its files; the image's boot unit starts the runner on
  every boot. The bootstrap token in the file has expired by a late start, so
  that runner is refused at hello, as on EC2.
- **A snapshot is taken through the runner's own connection**, as on EC2: the
  adapter asks its `RunnerArchives` port, the runner uploads to a
  `SnapshotBlobs` address, and a restore boots with `NESSA_RESTORE_URL` and
  `NESSA_RESTORE_SHA256`.
- **A call that failed before it was sent is `Unavailable`; a change whose
  answer was lost is `Uncertain`.** A rate limit (`rate_limited`), no
  capacity (`out_of_capacity`, `no_ready_machine`) and a key still being
  answered (`idempotency_in_progress`) did nothing and are `Unavailable`; a
  plan limit (`limit_reached`, `member_limit_reached`, `billing_required`, ...)
  is the `Quota` refusal; `snapshot_not_found` is `ImageNotAdmitted`; any 5xx
  answer to a change may have done it, and so may any failure after a change
  took effect.

## Rules

| Rule | What it means |
| --- | --- |
| `AtMostOneLive` | The key never has two live sandboxes, however many creates race and however late the listing is. Boat's Idempotency-Key is the authority. |
| `AnswersAgree` | Every create that answers a sandbox answers the same one. A create whose body Boat refused reads the key again rather than answering from its own guess. |
| `NoDeadAnswer` | No create answers a sandbox that was retiring or deleted when it answered. |
| `NoCreateAfterRetire` | After a destroy that saw every sandbox of the key, no create that began while Boat remembered the key makes another: Boat answers it the one it made before, which reads as retired. |
| `RetiredAnswered` | A create that starts after that destroy, while Boat remembers the key, answers `KeyRetired` (contract case 2). |

The lookup's own retired answer (`RetireCheck`) is not a defence: reading the
answered sandbox holds every rule without it. It saves a create for a key that
is already retired. Unlike EC2, the adapter needs no second listing after its
own create: while Boat remembers the key, a create in flight after a destroy
is answered the destroyed sandbox, never a new one.

## What the model leaves out

Boat keeps an Idempotency-Key for 24 hours, whether or not its sandbox still
exists, and a deleted sandbox leaves the listing. So once a day has passed
since a key's first create, Boat knows nothing that ties a new create to it:
a create for a destroyed key after that would make a new sandbox. The model
lets Boat forget only when no create is in flight, and its retire rules hold
for creates that began while the key was remembered. The key's incarnation
in its name is the authority that no wake asks for a destroyed key
(`NoRetiredKeyAsked`, [sandbox-lifecycle.md](sandbox-lifecycle.md)); the
provider's refusal is a second line that holds for that day, longer than EC2's
hour.

A destroy that runs while a lost-answer create's sandbox is not yet listed
cannot see it (`destroyed = "partial"`). The adapter answers a destroy that
found nothing `Uncertain`, and the controller's sweep (`list_deployment`)
stops the sandbox once it is listed; the leader also refuses its runner's
hello ([sandbox-lost-wake.md](sandbox-lost-wake.md)).

What Boat answers to a repeated key with another body, and to a repeated key
whose sandbox was deleted, is not in its documentation. The adapter reads
both safely (another body: look the key up again; a sandbox Boat no longer
has: retired); the live checks in the real-account issue confirm them.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Post`: a second caller's create lands while the first sandbox is not yet listed | `IdempotencyIsKey` | An adapter that sends a fresh Idempotency-Key with each create | `AtMostOneLive`, `AnswersAgree` |
| `Post`: a repeated create lands after the destroy and Boat answers the retired sandbox | `ReturnedStateRead` | A create that answers the sandbox Boat names without reading it | `NoDeadAnswer`, `RetiredAnswered` |
| `Retire`: Boat still lists, and answers, a sandbox it is deleting in the background | `LabelBeforeDelete` | A destroy that deletes without the retired label first | `NoDeadAnswer`, `RetiredAnswered` |

## Negative controls and witnesses

Probes in `scripts/state-docs/probes/sandbox-boat-key.mjs`.

| Probe | Expected to break |
| --- | --- |
| An adapter that sends a fresh Idempotency-Key with each create | `AtMostOneLive`, `AnswersAgree` |
| A create that answers the sandbox Boat names without reading it | `NoDeadAnswer`, `RetiredAnswered` |
| A destroy that deletes without the retired label first | `NoDeadAnswer`, `RetiredAnswered` |
| Witness: a create answers a sandbox | `Witness` |
| Witness: a create after the destroy answers retired | `Witness` |
| Witness: a create with another body is refused and still answers the sandbox | `Witness` |
| Witness: Boat forgets the key of a sandbox | `Witness` |
