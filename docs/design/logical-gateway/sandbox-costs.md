# What a team chat's sandbox costs, and how long a wake takes

A team chat's sandbox sleeps when the chat is idle and wakes for the next
turn. Sleeping saves money and makes that next turn wait. This page says what
the leader measures, what a wake cost on the one provider that can be run in
the build environment, and what the idle budget does to a team's monthly
bill. Measured on 2026-12-06 at commit `420c3924` plus the measuring change.

## What the leader measures

Every measure is a telemetry event (`nessa-telemetry`, `Shape::Measure`) with
a `provider` label, and one `sandbox measure` log line. None of them is new
state: each is read off a committed sandbox record write as the audit records
it (`MeteredAudit`), or off the time a provider call took (`MeteredProvider`).
A write the audit refuses is not measured.

| Measure | Kind | Read from |
| --- | --- | --- |
| `nessa.sandbox.wakes` | counter | a `Waking` record is written |
| `nessa.sandbox.wake.duration{phase="provider_start"}` | seconds | the provider's `create` or `restore` call |
| `nessa.sandbox.wake.duration{phase="hello"}` | seconds | `Waking` written until the runner's hello is accepted |
| `nessa.sandbox.wake.duration{phase="runner_setup"}` | seconds | the runner's first hello: its process start until it was ready to dial, the restore included |
| `nessa.sandbox.wake.duration{phase="restore"}` | seconds | the runner's first hello: fetching and unpacking the snapshot |
| `nessa.sandbox.wake.duration{phase="dial"}` | seconds | the runner's first hello: ready to dial until the connection opened |
| `nessa.sandbox.wake.duration{phase="adopt"}` | seconds | the hub: a connection registered until the runner says it adopted |
| `nessa.sandbox.hellos.refused{phase=reason}` | counter | the admission refuses a hello; the `phase` label carries the reason |
| `nessa.sandbox.lost_wakes` | counter | a wake times out |
| `nessa.sandbox.awake.seconds` | counter, seconds | a record leaves `Awake` |
| `nessa.sandbox.snapshot.duration` | seconds | the provider's `snapshot` call |
| `nessa.sandbox.snapshot.bytes` | bytes | a record takes a new snapshot |
| `nessa.sandbox.orphans.swept` | counter | the sweep confirms it destroyed an instance no record names |

The runner phases are the runner's own times, carried by its hello
(`timings` in `protocol/internal/sandbox-runner.schema.json`) and recorded
by the admission for a first hello only, so each wake has one of each. The
machine's boot is what is left of `hello` after `provider_start`,
`runner_setup` and `dial`. These four and the refused hellos are measured
where they are known, not read off a record write.

The contract (section 8.3 of the P2-6 plan) also names the phases `record`,
`launch`, `resume` and `first_token`, and the measure
`nessa.sandbox.frames.refused`. They are not built:

- `launch`, `resume` and `first_token` happen in the agent harness, which
  already logs its own start phases (`nessa_sdk::timing`). The experiment
  below measures them from outside as "wake and turn" against "warm turn".
- `record` is one store write, too short to matter beside the others.
- Refused frames are counted where a connection is refused, at its hello
  (`hellos.refused`). A frame the run table drops on an adopted connection
  is logged, not counted.
- `awake.seconds` has no `size` label: every sandbox of a deployment has the
  one size its template names.

The OpenTelemetry sink exports spans only, so today these measures reach the
log and any sink that asks for measures, and no dashboard.

## Wake latency

`node verification/desktop/scripts/sandbox-wake-costs.mjs --sizes 10,500 --wakes 20`
starts a gateway on the local-process provider with the real runner, fills
the chat's workspace from this repository's `node_modules` (real package
files, so the snapshot compresses as a real workspace does), and then twenty
times lets the sandbox sleep, sends a turn that wakes it, and sends one more
turn while it is awake. The agent is the scripted stress agent, so a turn is
almost all overhead. A turn holds the sandbox awake while the workspace is
filled, and after every wake the script counts the restored files' bytes and
stops if they are not the bytes it filled.

| Workspace | Snapshot | Sleep (snapshot) p50 / p95 | Provider start p50 / p95 | Hello p50 / p95 | Restore p50 / p95 | Wake and turn p50 / p95 | Warm turn p50 / p95 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 14 MB, 5 wakes | 3.2 MB | 0.17 s / 0.22 s | 6 ms / 8 ms | 0.42 s / 0.47 s | 0.35 s / 0.41 s | 1.68 s / 1.76 s | 1.23 s / 1.24 s |
| 526 MB, 5 wakes | 142 MB | 3.3 s / 4.6 s | 0.29 s / 2.3 s | 6.3 s / 7.3 s | 5.9 s / 7.1 s | 7.8 s / 8.8 s | 1.44 s / 1.54 s |

Dial and adopt are 1 to 2 ms each on one machine. The first measurement of
this table (twenty wakes, before sandbox chats had MCP servers) read a warm
turn of 0.69 s at 14 MB; the five stand-ins every session now opens account
for the rest.

- **Target met locally.** The target is a p95 of 15 s from wake to first
  token at 500 MB. The local provider's p95 for the whole wake and turn is
  8.8 s. Almost all of it is the restore (download and extract) inside
  `hello`.
- **The restore is the wake.** At 526 MB the restore is 5.9 s of the 6.3 s
  hello; the runner's other setup, the dial and the adoption together are
  under 10 ms.
- **A turn in a big workspace.** A warm turn used to take 1.0 s longer at
  526 MB than at 14 MB, because the runner hashed every file of the
  workspace before and after each run to say whether the run changed it.
  It now compares a stamp of each entry's size, mode, times and inode, which
  reads no file, and the difference is 0.2 s: what is left is one `stat` per
  file, twice, so it grows with the number of files and not their bytes.
- **Not measured.** 5 GB: the local composition refuses a snapshot over
  256 MiB, and the build environment has 9 GB of disk. Cloudflare
  (`standard-1`), Fly (`shared-cpu-1x`, 2 GB) and EC2 (`t4g.medium`): no
  account in the build environment. The script takes any provider the
  gateway is configured with, so the same table can be filled in from a
  hosted deployment. The AWS research expects an EC2 stop and start to take
  20 to 60 s, which would miss the target and sits past the 30 s flag.

## Cost

The same script replays a synthetic team against four idle budgets
(`lib/sandbox-cost-model.mjs`, checked by its own tests). Nobody has given a
real team's chat timestamps yet, so the trace is made up and its numbers are
the assumptions to argue with:

- 10 team chats, one per person, each worked on for 4 hours in a row on 22
  working days a month.
- Inside those hours turns arrive at random (Poisson), 8 an hour, and run for
  90 s on average.
- A wake and a sleep each keep the sandbox up for 5 s more.
- A sleeping sandbox keeps one 150 MB snapshot, and its disk where the
  provider bills a stopped disk.

| Idle budget | Awake hours per chat per day | Wakes per chat per day | Turns that wait for a wake | Fly | Cloudflare | EC2 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 min | 1.26 | 22.4 | 69% | $16.95 | $17.62 | $17.41 |
| 2 min | 1.61 | 19.7 | 61% | $18.28 | $21.04 | $19.94 |
| 5 min | 2.41 | 13.2 | 41% | $21.38 | $29.00 | $25.86 |
| 15 min | 3.67 | 4.1 | 13% | $26.27 | $41.55 | $35.18 |

Dollars are for the whole team for a month, sandboxes only: no gateway, no
database, no model usage.

- **The shortest budget is the cheapest and the worst to use.** At 1 minute
  two turns in three wait for a wake. At 15 minutes one in eight does, for
  $9 to $24 more a month for the whole team.
- **Recommendation: keep the default of 15 minutes.** Every provider stays
  under the plan's $60 to $70 a month for ten people, and it is the only
  budget here where a wake is the exception. On EC2, where a wake is expected
  to take tens of seconds, a shorter budget would make most turns slow.
- Fly is the cheapest awake. Its stopped disk ($12 a month for ten 8 GB
  disks) is most of its bill at short budgets. Cloudflare bills no stopped
  disk and the most per awake second.

### Prices used

Read on 2026-12-06. Included monthly allowances are ignored, so the real
bills are a little lower.

| Provider | Awake | Asleep | Snapshot |
| --- | --- | --- | --- |
| Fly `shared-cpu-1x`, 2 GB | $12.70 a month running ($6.70 for 1 GB and $6.00 for the second GB), billed by the second | stopped root disk $0.15 per GB-month, 8 GB | R2: $0.015 per GB-month, $4.50 per million writes, $0.36 per million reads |
| Cloudflare `standard-1` (half a vCPU, 4 GiB, 8 GB disk) | memory $0.0000025 per GiB-second, disk $0.00000007 per GB-second, CPU $0.00002 per vCPU-second on use, taken as 20% busy; $5 a month for the plan | nothing | R2, as above |
| EC2 `t4g.medium`, us-east-1 | $0.0336 an hour | EBS $0.08 per GB-month, 10 GB | S3: $0.023 per GB-month |

Sources: [Fly.io resource pricing](https://docs.fly.io/about/pricing),
[Cloudflare Containers pricing](https://developers.cloudflare.com/containers/pricing/),
[Cloudflare R2 pricing](https://developers.cloudflare.com/r2/pricing), and
for EC2, EBS and S3 the AWS hosting research of 2026-12-05.
