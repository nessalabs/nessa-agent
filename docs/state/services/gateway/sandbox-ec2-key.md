---
id: gateway-sandbox-ec2-key
title: "One instance key at EC2: the client token makes one instance, and a
  terminated one retires the key"
kind: statechart
status: implemented
parent: gateway
summary: "The EC2 adapter sends key.name() as the client token of every
  RunInstances for a key, so EC2 itself answers a repeated create with the
  instance it already made. A retry whose user data changed is refused by EC2
  and reads the key again; a create that EC2 answers with a terminated instance,
  or that finds one listed after it made its own, answers retired."
sources:
  - docs/state/tla/services/gateway/SandboxEc2Key.tla
  - crates/nessa-sandbox/src/infrastructure/ec2.rs
  - crates/nessa-sandbox/src/infrastructure/ec2/query.rs
  - crates/nessa-aws/src/query.rs
  - crates/nessa-aws/src/sigv4.rs
  - crates/nessa-aws/src/credentials.rs
  - crates/nessa-sandbox/src/infrastructure/ec2/boot.rs
  - crates/nessa-sandbox/src/infrastructure/ec2/fake.rs
  - crates/nessa-sandbox/tests/ec2.rs
  - verification/eval/enterprise/stories/sandbox-ec2-provider-play.ts
  - deploy/aws/README.md
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxEc2Key.tla
  config: tla/services/gateway/SandboxEc2Key.cfg
  steps:
    Begin: "The controller asks the adapter to create the instance key."
    Appear: "EC2's tag listing catches up with an instance it made."
    Forget: "EC2 forgets the client token of a terminated instance."
    Lookup: "The adapter lists the key's instances by tag, terminated ones included:
      a terminated one answers retired, a live one is the answer."
    Post: "The adapter sends RunInstances with the client token key.name(): EC2
      makes the instance, answers the one it made before, or refuses other
      parameters; the answer may be lost."
    Check: "After a delivered create the adapter lists the key again and, if the key
      was destroyed meanwhile, terminates its new instance and answers retired."
    Destroy: "The controller destroys the key: the adapter terminates every instance
      it lists."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T07:31:00.915Z
  config: tla/services/gateway/SandboxEc2Key.cfg
  modelDigest: 73a4d78c9552a8e5a5af36170e7f8477338b729540481d8659ab3368839a35b0
  states: 828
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
# One instance key at EC2

An AWS cell runs each team chat's sandbox as one EC2 instance. The sandbox
controller names every instance by its key `{sandbox}-{inc8}-g{gen}` and asks
the provider for it again whenever an answer was lost. Unlike Fly Machines
([sandbox-provider-key.md](sandbox-provider-key.md)), EC2 has an idempotency
key of its own: `RunInstances` takes a client token of up to 64 characters.
The adapter always sends `key.name()`, which is at most 63. EC2 then answers a
second `RunInstances` with the same token and the same parameters with the
instance the first one made, and refuses one whose parameters differ
(`IdempotentParameterMismatch`) without making anything. That refusal is the
one guarantee of a single instance per key; the adapter never decides it from
a listing.

```mermaid
stateDiagram-v2
    [*] --> Lookup: create(key)
    Lookup --> Retired: a terminated instance carries the key
    Lookup --> Answered: a live instance carries the key
    Lookup --> Post: none listed
    Post --> Check: EC2 made the instance
    Post --> Answered: EC2 answers the instance it made before
    Post --> Retired: EC2 answers an instance it has terminated
    Post --> Lookup: other parameters under the token (the listing has not caught up)
    Post --> Unavailable: still refused after the retries
    Post --> Uncertain: the answer was lost (the instance may exist)
    Check --> Answered: no terminated instance carries the key
    Check --> Retired: the key was destroyed meanwhile; the new instance is terminated
    Retired --> [*]
    Answered --> [*]
    Uncertain --> [*]
    Unavailable --> [*]
```

## The adapter

`Ec2SandboxProvider` (`crates/nessa-sandbox/src/infrastructure/ec2.rs`) calls
EC2 through `Ec2QueryApi` (`ec2/query.rs`), a small client of the EC2 Query
API. Each request is signed with Signature Version 4 (`crates/nessa-aws/src/sigv4.rs`) from an
`AwsCredentials` source (`crates/nessa-aws/src/credentials.rs`): the gateway's instance role
through the instance metadata service, or fixed keys for a live test. There is
no AWS SDK in the tree. `FakeEc2` (`ec2/fake.rs`) is an HTTP server that
speaks the same API, checks every signature and keeps EC2's client token
rules; the provider contract, `tests/ec2.rs` and the stress step `sandboxEc2`
(fixture `ec2Host`, `local_sandbox_host --fake ec2`) run the real adapter
against it.

- **A retry may carry other parameters, and that is not an error.** The user
  data holds the bootstrap token and, on a restore, a presigned download
  address. A retried create reveals and presigns again, so its user data can
  differ from the first request's. EC2 refuses it, and the adapter reads the
  key again until the listing shows the first instance, which is the answer.
- **The instance EC2 answers is read before it is believed.** A repeated
  `RunInstances` answers the instance of the first, in whatever state it is
  now. One that is shutting down means the key was destroyed, so the create
  answers `KeyRetired`. Once the instance is terminated EC2 refuses the token
  with `IdempotentInstanceTerminated`, which is the same answer.
- **Only instances that carry `nessa_key` are sandboxes.** The gateway, the
  NAT instance and an AMI build carry the cell's `nessa_deployment` tag too.
  Every listing also filters on the tag key `nessa_key`, so `list_deployment`
  and the sweep never see or touch them.
- **An instance EC2 does not know yet is not a terminated one.** EC2 can
  answer `InvalidInstanceID.NotFound` for an instance it has just made. A
  terminate that gets it leaves the destroy `Uncertain`, and a stop is
  `Unavailable`, so both are asked again.
- **Tags are written with the instance.** `RunInstances` carries the labels of
  `labels.rs` as the instance's tags in the same call, so there is no moment
  when an instance exists without the key it belongs to. Every other call
  finds the key's instances by the tag `nessa_key`.
- **EC2's states read as the port's.** `pending` is Starting, `running`
  Running, `stopping` Stopping, `stopped` Stopped, `shutting-down` and
  `terminated` Gone.
- **Every spec field reaches the instance, or the create is refused.** The
  image is found by the tags `nessa_image` and `nessa_deployment` on an AMI the
  account owns, written by the stack's image build (`deploy/aws/cdk/lib/sandbox-image.ts`); none is `ImageNotAdmitted`. The size is
  looked up in `Ec2Config.sizes`, a table of instance types, and the disk is
  the root volume's size, written to the root device the AMI names; a size
  not in the table, a disk above `max_disk_gib` or a disk smaller than the
  AMI's own root volume is `SizeNotOffered`. The fake-API test
  `spec_esbx_004_every_spec_field_reaches_the_instance_or_is_refused` destructures
  `SandboxSpec` without `..`.
- **The boot environment is the user data.** `ec2/boot.rs` owns its one
  format: one `export NAME='value'` line per variable, at most 16 KB. Each
  name passes `EnvName`, the one owner of that grammar, before it is written,
  and each value is single-quoted. The AMI's boot unit reads the text from
  the instance metadata service as root, evaluates it and replaces itself
  with the runner; it decides nothing about names or values itself. Only the
  gateway's role can write an instance's user data. Secret values are revealed through `SecretSource` when
  the instance is made and appear in no tag, no answer and no log line. They
  do stay in the instance's `userData` attribute and in cloud-init's
  root-only copy on its disk until the instance is terminated, so an AWS
  principal that may call `DescribeInstanceAttribute` in the account can read
  them; the account is the trust boundary (`deploy/aws/README.md`). The
  launch template gives the instance no instance profile, so nothing inside
  holds AWS credentials; the runner's nftables keeps turn uids away from the
  metadata address.
- **A subnet is chosen by the key.** With several subnets configured, the
  adapter picks one from a hash of `key.name()`, so a retry sends the same
  parameter and EC2's idempotency still holds. A zone with no capacity
  answers `Unavailable` for that key; the next generation is another key and
  hashes again.
- **A snapshot is taken through the runner's own connection.** EC2 has no
  exec call, and the sandbox has no instance profile for Systems Manager. The
  adapter asks its `RunnerArchives` port, which reaches the runner's one
  snapshot handler over the connection the runner dialled to the leader. The
  runner uploads to a `SnapshotBlobs` address, and a restore boots with
  `NESSA_RESTORE_URL` and `NESSA_RESTORE_SHA256`, as on every provider.
- **A call that failed before it was sent is `Unavailable`; a change whose
  answer was lost is `Uncertain`.** A refusal EC2 documents as having done
  nothing (throttling as `RequestLimitExceeded`, no capacity) is
  `Unavailable`, and a quota code is the `Quota`
  refusal. Any other 5xx answer to a change is `Uncertain`, since the change
  may have been applied; so is any failure after a change took effect.

## Rules

| Rule | What it means |
| --- | --- |
| `AtMostOneLive` | The key never has two live instances, however many creates race and however late the listing is. EC2's client token is the authority. |
| `AnswersAgree` | Every create that answers an instance answers the same one. A create refused for its parameters reads the key again rather than answering from its own guess. |
| `NoDeadAnswer` | No create answers an instance EC2 had already terminated when it answered. |
| `NoCreateAfterRetire` | After a destroy that saw every instance of the key, an instance made for it anyway (EC2 forgot the token of the terminated one) is terminated again by the create that made it. |
| `RetiredAnswered` | A create that starts after that destroy answers `KeyRetired` (contract case 2). |

The lookup's own retired answer (`RetireCheck`) is not a defence: the read of
the answered instance and the check after the create hold every rule without
it. It saves a `RunInstances` for a key that is already retired.

## What the model leaves out

EC2 lists a terminated instance for about an hour and remembers its client
token for longer, without promising how long. While the token is remembered
a create with the same parameters is refused as retired. A create with other
user data (a restore presigns again) may be refused for its parameters
instead; with the terminated instance no longer listed, that create answers
`Unavailable` on every attempt rather than `KeyRetired`. It still makes no
instance. Once both are gone EC2 knows nothing of the key, and a create for
it would make a new instance. The key's incarnation in its
name is the authority that no wake asks for a destroyed key
(`NoRetiredKeyAsked`, [sandbox-lifecycle.md](sandbox-lifecycle.md)); the
provider's refusal is a second line that holds for that time.

A destroy that runs while a lost-answer create's instance is not yet listed
cannot see that instance (`destroyed = "partial"`). The adapter answers a
destroy that found nothing `NotFound`, and the controller's sweep
(`list_deployment`) stops the instance once it is listed; the leader also
refuses its runner's hello ([sandbox-lost-wake.md](sandbox-lost-wake.md)).

A `start` boots the instance with the user data it was made with. The
bootstrap token in it has expired by then, so the runner of a late start is
refused at hello; every wake the controller asks for is a new generation with
a new instance.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Post`: a second caller's create lands while the first instance is not yet listed | `TokenIsKey` | An adapter that sends a fresh client token with each create | `AtMostOneLive`, `AnswersAgree` |
| `Post`: a repeated create lands after the destroy and EC2 answers the terminated instance | `ReturnedStateRead` | A create that answers the instance EC2 names without reading its state | `NoDeadAnswer` |
| `Forget`: EC2 forgets the token, and a create that looked the key up before the destroy lands after it | `CheckAfterPost` | A create that answers its new instance without listing the key again | `NoCreateAfterRetire` |

## Negative controls and witnesses

Probes in `scripts/state-docs/probes/sandbox-ec2-key.mjs`.

| Probe | Expected to break |
| --- | --- |
| An adapter that sends a fresh client token with each create | `AtMostOneLive`, `AnswersAgree` |
| A create that answers the instance EC2 names without reading its state | `NoDeadAnswer` |
| A create that answers its new instance without listing the key again | `NoCreateAfterRetire` |
| Witness: a create answers an instance | `Witness` |
| Witness: a create after the destroy answers retired | `Witness` |
| Witness: a create with other parameters is refused and still answers the instance | `Witness` |
| Witness: EC2 forgets the token of a terminated instance | `Witness` |
