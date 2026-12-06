# A team gateway in the team's own AWS account

## User intent

An admin sets up Nessa for their team on AWS from the app: pick an AWS
profile, and Nessa creates or updates one CloudFormation stack that holds
everything, shows what will change first, and then lets the admin invite
people. Only invited people can sign in. Nothing about the team is kept
outside the admin's own AWS account.

The stack is a CDK app, [deploy/aws/cdk](../../../deploy/aws/cdk/README.md).
The app deploys its synthesized template as a change set.

## Requirements

- **AWSDEP-001**: Everything Nessa makes in an account is one stack named Nessa, and the stack deploys from its committed template alone.
  Required scenarios: one-stack, body-only, fits-one-request, committed-template-current, every-resource
- **AWSDEP-002**: What holds a team's data is private, encrypted, audited, and kept when the stack is deleted. Only the gateway's ports 80 and 443 are open to the world.
  Required scenarios: kept-on-delete, private-and-encrypted, closed-network, audited
- **AWSDEP-003**: The gateway's role may do exactly what is listed, and what it may launch, stop or read is held to its own deployment.
  Required scenarios: exact-statements, no-wildcard-actions, held-to-deployment
- **AWSDEP-004**: A sandbox has no role and nothing reaches into it. The stack leaves the image, size, subnet and user data of a launch to the provider and never writes the tag that marks a sandbox.
  Required scenarios: provider-owns-the-launch, nothing-reaches-in, never-marks-a-sandbox
- **AWSDEP-005**: Only people an admin invited can sign in.
  Required scenarios: invite-only
- **AWSDEP-006**: An update keeps the gateway and the NAT instance. The gateway installs the release it is told to on every boot, after checking its sha256. It is told to run sandboxes only when the stack names a sandbox image, since a gateway told to run them without one refuses to start, and it starts only after `nessa deployment check` finds its database fit for the release. Every instance takes the metadata service v2 only.
  Required scenarios: image-kept, boots-the-named-release, no-sandboxes-without-an-image, checks-the-database-before-it-starts, metadata-v2
- **AWSDEP-007**: The stack's outputs are the values the hosted gateway, the EC2 sandbox provider and the app read.
  Required scenarios: outputs
- **AWSDEP-008**: The defaults are the smallest sizes that work, nothing bills by the hour that an instance can do, and old versions, unfinished uploads and old logs expire.
  Required scenarios: small-by-default, old-data-expires
- **AWSDEP-009** [model]: The app applies only the change set the admin approved, by executing that change set, and asks again for the same one when the answer is lost. A change set that no longer fits the stack is planned again and shown again. An answer for an earlier run of the flow changes nothing.
  Model rules: gateway-aws-team-gateway-setup#AppliedIsShown, gateway-aws-team-gateway-setup#OneExecute, gateway-aws-team-gateway-setup#ShownMatchesForm
  Required scenarios: only-the-approved-change-set-is-executed, a-lost-execute-asks-for-the-same-change-set-again, a-change-set-that-no-longer-fits-is-planned-again, an-answer-for-another-run-changes-nothing, going-back-discards-the-shown-change-set, a-lost-execute-answer-runs-the-change-set-once, someone-elses-update-sends-the-admin-back-to-a-fresh-change-set, going-back-leaves-no-change-set, a-late-plan-from-an-earlier-run-does-not-replace-the-shown-changes, an-execute-is-not-asked-again-once-the-admin-has-started-over, an-execute-says-whether-the-change-set-ran
- **AWSDEP-010** [model]: The app removes only a stack whose first creation failed, and plans nothing against a stack named Nessa that lacks the deployment tag. Going back deletes the change set and never a stack: the empty stack a first change set leaves in review stays, and reads as not created.
  Model rules: gateway-aws-team-gateway-setup#NeverDeleteHeld, gateway-aws-team-gateway-setup#ForeignUntouched
  Required scenarios: only-a-stack-whose-first-creation-failed-is-removed, a-foreign-stack-ends-the-flow, a-failed-first-creation-is-removed-and-tried-again, a-failed-update-offers-no-removal, a-foreign-stack-is-never-planned-against, going-back-never-deletes-a-stack
- **AWSDEP-011** [model]: The flow answers ready only after termination protection is on and the gateway itself says it serves the release. A stack found without protection is repaired first. "Says it serves" is the gateway answering `/health` with 200 at its own name over TLS, with the header `x-nessa-release` naming the release. The boot script restarts the gateway first and waits until the running gateway process is the installed release's program and answers `/health` locally; only then does it give the TLS front the header for that release and restart the front. Until then the front keeps the earlier release's header, or on a first boot has no configuration at all. So the answer needs the bundle installed, the name reachable, and a gateway of that release behind it. The app asks until it hears that or runs out of asks.
  Model rules: gateway-aws-team-gateway-setup#ReadyIsReal
  Required scenarios: ready-follows-protection-and-the-gateways-own-answer, a-stack-found-without-protection-is-repaired-first, a-first-setup-is-ready-once-protected-and-served, an-update-the-gateway-does-not-boot-is-not-ready, a-found-stack-gets-protection-before-it-is-ready, the-health-answer-names-the-installed-release, the-gateway-is-asked-until-it-names-the-release
- **AWSDEP-013**: The app's CloudFormation calls say what the form and the release say and nothing else. A first change set carries the form, the release, the host image and the deployment tags. An update keeps every value the stack already has except the release. A stack named Nessa without the deployment tag is never changed, a refused profile reads as denied, and a stack CloudFormation cannot move is named instead of guessed at.
  Required scenarios: a-first-plan-carries-the-form-the-release-and-the-deployment-tags, an-update-keeps-every-earlier-value-but-the-release, a-stack-without-the-tag-is-foreign-and-untouched, a-refused-profile-reads-as-denied, a-stack-that-needs-a-hand-is-named, a-change-set-that-fails-leaves-nothing-behind, a-change-set-still-being-made-is-waited-for, a-review-stack-without-the-tag-is-an-empty-stack-not-a-foreign-one, a-change-set-whose-answer-was-lost-is-found-by-its-name
- **AWSDEP-014**: The app signs its AWS calls with the keys of the profile the admin picked. It asks the AWS CLI for them (`aws configure export-credentials`), which covers single sign-on, assumed roles and credential processes, and asks again shortly before they expire. Without the AWS CLI a profile that keeps an access key in the credentials file still works; any other says it needs the AWS CLI. What the AWS CLI refuses is shown as it said it.
  Required scenarios: a-profile-gives-the-keys-the-aws-cli-exports-and-asks-again-near-expiry, without-the-aws-cli-a-profile-with-keys-in-the-file-still-works, what-the-aws-cli-refuses-is-said-and-nothing-is-kept, the-aws-cli-is-asked-for-the-profile-and-its-refusal-is-read
- **AWSDEP-015**: A first setup takes the region's current Amazon Linux 2023 image from AWS's own public parameter, and makes nothing when the region names none.
  Required scenarios: a-first-setup-takes-the-regions-current-amazon-linux-image
- **AWSDEP-012**: The profiles the admin picks from are the ones in the AWS config and credentials files, each with its region and how it gets credentials. Listing them reads no secret.
  Required scenarios: profiles-come-from-both-files-with-their-region-and-kind, no-secret-is-read-into-a-profile, missing-files-list-no-profiles, a-listed-profile-can-be-opened-from-every-surface
- **AWSDEP-016**: The gateway on the admin's computer holds one open setup, and the window drives it. Opening a setup for a profile leaves any earlier one: its calls stop at once, including one under way, and AWS keeps whatever it had started. The methods are offered only by a gateway that serves its own computer, never by a hosted one, since they read that computer's AWS profiles. Every press names the setup and the attempt the window saw; a press that names another is refused and calls nothing in AWS. A setup's name is not used again after the gateway restarts: each start of the gateway draws its own range of names at random, so a press a window kept from before a restart is refused by the setup that came after, and two setups in the evidence file do not share a name, short of two starts drawing the same number out of four billion. A press answers at once with the setup as it now stands, and the work goes on behind it, so the window reads the setup again to follow it. A setup needs a profile that is filed and a region.
  Required scenarios: every-walk-keeps-one-open-setup-and-refuses-presses-for-any-other, a-press-answers-at-once-and-the-work-goes-on, a-press-from-an-earlier-view-is-refused-and-calls-nothing, picking-a-profile-again-leaves-the-earlier-setup, a-setup-that-is-left-stops-asking-at-once, a-setup-needs-a-known-profile-and-a-region, closing-ends-the-setup-and-only-its-own, setups-of-two-gateway-lifetimes-never-share-a-name, a-press-kept-from-before-a-restart-is-refused-by-the-gateway-that-came-after
- **AWSDEP-017**: Every change the setup asks of AWS is kept as evidence: making a change set, deleting one, applying one, turning deletion protection on, and removing the stack. Each record names the setup, the attempt, the profile and region, the change set when there is one, and the person whose press or opening led to the call. A record is written before the call and again with what AWS answered, both under the person who asked, whoever presses or leaves in between. Starting over does not wait for a call that is still out, so calls can overlap: each answer is recorded under the attempt and the person of its own asking, in whatever order the answers come back. An applied change set gets one more when the stack settles, saying applied or undone and which change set the stack settled on; when the setup stops following the change without seeing it settle, the record says that instead. Only an answer the flow accepts for the current attempt ends such a record, so a late answer about an earlier attempt ends nothing, and an apply whose answer comes after the admin started over is recorded as not followed instead of joining the later attempt. Each of these is one call in AWS and nothing changes AWS outside them: a change set whose changes cannot be read is deleted by its own recorded call, after the record of the change set that was made, and if AWS refuses the deletion that answer is kept too. When the admin has started over before the changes were read, the change set is left and its record names it. A call whose asking cannot be recorded is not made. A record that cannot be written shows on the setup as trouble that later steps do not hide, and that setup asks AWS for nothing more, even once records can be written again. Leaving a setup records, for each change that was asked for and has no ending yet, that its outcome is not known and who left; an answer that arrives after that is not recorded over it. When that record cannot be written the setup is still left and the caller is told, and a setup being opened in its place is not opened. The gateway keeps the evidence in `aws-setup-audit/events.jsonl` in its own private data folder, one line per record with its own id, each written and synced before the setup goes on, stamped with the time it was written, not the time AWS acted. The file is on the admin's computer only: it is not copied to the account, nothing reads it back yet, and a gateway that stops while a call is under way leaves that call's asking without an ending. A record of a plan names what was offered, not the form that was typed.
  Required scenarios: every-change-in-aws-is-kept-with-who-asked-and-how-it-ended, a-change-aws-undid-and-its-removal-are-kept, nothing-is-asked-of-aws-when-the-asking-cannot-be-kept, a-lost-record-of-how-a-change-ended-stays-visible-and-nothing-more-is-asked, leaving-a-change-under-way-is-kept-with-who-left, a-leaving-that-cannot-be-kept-is-answered-and-the-setup-is-still-closed, a-record-names-who-asked-whoever-presses-or-leaves-afterwards, a-refused-and-a-lost-apply-and-a-discard-are-kept, protection-turned-on-when-a-stack-is-found-names-who-opened-the-setup, leaving-while-aws-is-being-asked-is-kept-once-and-never-relabelled, a-setup-is-not-opened-when-leaving-the-earlier-one-cannot-be-kept, an-answer-that-comes-after-a-later-call-is-kept-under-its-own-asking, a-change-set-that-cannot-be-shown-is-deleted-under-its-own-record, a-late-word-on-an-earlier-change-does-not-end-the-record-of-a-later-one, every-changing-call-aws-received-has-its-asking-kept, a-late-answer-to-an-earlier-apply-is-not-followed-with-a-later-one, calls-that-overlap-in-any-order-each-keep-their-own-record, an-apply-asked-twice-in-any-order-ends-once-each-time-it-is-followed, evidence-is-kept-on-disk-in-the-order-it-was-given, a-folder-that-cannot-be-written-is-an-answer
- **AWSDEP-018**: The window can ask where the team gateway answers, to name it on the page and to hand it to Join an organization. The gateway answers only for the open setup: a setup that moved on or is not open is refused, and so is a read that was under way when its setup was left, whatever AWS said. The answer is the https origin made from the stack's `GatewayName` output and nothing else of the stack, or none while the stack names none. It is a read: nothing in AWS changes, so it leaves no evidence (AWSDEP-017). In the window, a read that got no answer is never shown as an empty one: the open setup, the profiles and the address each say that they could not be read and offer to read again, so a setup that is going is not offered a new profile because one read failed. A step the gateway stopped in, saying what went wrong, is at rest in the window: it shows what was said, stops reading, and offers to look again or to use another profile.
  Required scenarios: the-address-is-answered-only-for-the-open-setup, a-stack-that-names-no-address-is-answered-as-none, an-address-read-while-the-setup-is-left-is-not-answered

## Plan

- [x] `stack` The CDK app, its template, cdk-nag and the checks in CI, and the template in each release.
- [x] `setup-model` Model finding, creating and updating the stack from the app as a state machine and check it: [the setup flow](../../../docs/state/services/gateway/aws-team-gateway-setup.md), 972 states, six rules, fourteen negative controls.
- [x] `setup-flow` The flow's rules in code (`crates/nessa-aws-setup`), walked through every transition.
- [x] `setup-calls` The CloudFormation calls behind the flow (`crates/nessa-aws-setup/src/infrastructure/cloudformation.rs`) on the signed call every AWS client shares, and an HTTP stand-in that refuses what CloudFormation refuses.
- [x] `setup-adapters` Credentials for the picked profile, the host image, and the gateway's own answer.
- [x] `setup` AWS setup in the app: the gateway methods the window calls (`cloud.aws.*`), and the stress step `awsSetup`.
- [x] `desktop` The desktop flow: Devices, Add a cloud, AWS: profile, what is created, the changes first, the work, and Connect, which hands the address to Join an organization. Inviting is the Team page of the gateway that was made.
- [ ] `live-run` A run against a real account.

## Verification

- AWSDEP-001 to AWSDEP-008: `deploy/aws/cdk/test/stack.test.ts`, run by the `gateway-contract` job of the pull request gate with cdk-nag, cfn-lint and shellcheck. No check needs an AWS account.
- AWSDEP-009 to AWSDEP-011: `crates/nessa-aws-setup/src/domain/setup.rs` walks every transition, and `crates/nessa-aws-setup/tests/session.rs` runs every whole setup twice (`spec_awsdep_NNN_scenario`): against an in-memory CloudFormation, and through the real client against an HTTP stand-in that checks each request's signature, reads the committed template, and refuses what CloudFormation refuses. The model has fourteen negative controls.
- AWSDEP-016: `crates/nessa-aws-setup/src/domain/desk.rs` walks every sequence of opening and closing six deep, and `crates/nessa-aws-setup/tests/desk.rs` runs the holder of the open setup against the in-memory CloudFormation. The stress step `awsSetup` drives the same methods through a running gateway against the HTTP stand-in: a rolled back creation removed and tried again, a stale press refused, ready only after protection and the gateway's answer.
- AWSDEP-018: `crates/nessa-aws-setup/tests/desk.rs` asks for the address of no setup, the open one, one that moved on, one that was closed, and one left while AWS was being asked; `src/desktop/devices/ui/aws-setup.test.tsx` fails each of the page's three reads and reads again; the stress step `awsSetup` ends in the window, where Connect hands the address to Join an organization.
- AWSDEP-017: `crates/nessa-aws-setup/tests/desk.rs` reads the evidence of a first setup, a rolled back one and its removal, a leaving, two plans that overlap, and a store that refuses; `crates/nessa-aws-setup/src/application/ledger.rs` walks every order of overlapping calls; `crates/nessa-aws-setup/tests/session.rs` holds the changing calls the stand-in received to the askings that were kept; `crates/nessa-aws-setup/src/infrastructure/audit.rs` checks the file the gateway keeps.
- AWSDEP-013 to AWSDEP-015, and the asking half of AWSDEP-011: the same file, the real adapters against the stand-in (which also answers the parameter store and the gateway's `/health`), and a small program standing in for the AWS CLI.

## What a run against a real account still has to show

The stand-in is written from CloudFormation's documentation. These are the
places where the client depends on what CloudFormation answers, and the first
run against a real account checks each:

- A stack that is not there answers `ValidationError` with "does not exist".
- Executing a change set that already ran, or that an update made obsolete,
  answers `InvalidChangeSetStatus` or `ChangeSetNotFound`, and the stack names
  the change set that last changed it.
- Reading the stack right after a change set is executed already shows it
  changing.
- A stack shows the deployment tag from the moment its first change set is
  executed. (Whether an empty stack in review shows it does not matter: the
  client reads any stack in review as not created.)
- An update's change set keeps the stack's tags.
- `aws configure export-credentials --format process` answers for a single
  sign-on profile, and what it says when the sign-on has expired.
- The gateway's name answers `/health` over TLS with the release header once
  the boot has finished.
