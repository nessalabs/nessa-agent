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
- **AWSDEP-006**: An update keeps the gateway and the NAT instance. The gateway installs the release it is told to on every boot, after checking its sha256. Every instance takes the metadata service v2 only.
  Required scenarios: image-kept, boots-the-named-release, metadata-v2
- **AWSDEP-007**: The stack's outputs are the values the hosted gateway, the EC2 sandbox provider and the app read.
  Required scenarios: outputs
- **AWSDEP-008**: The defaults are the smallest sizes that work, nothing bills by the hour that an instance can do, and old versions, unfinished uploads and old logs expire.
  Required scenarios: small-by-default, old-data-expires

## Plan

- [x] `stack` The CDK app, its template, cdk-nag and the checks in CI, and the template in each release.
- [x] `setup-model` Model finding, creating and updating the stack from the app as a state machine and check it: [the setup flow](../../../docs/state/services/gateway/aws-team-gateway-setup.md), 972 states, six rules, fourteen negative controls.
- [ ] `setup` AWS setup in the app: profiles, find the stack, change set, progress.
- [ ] `desktop` The desktop flow: Add a cloud, AWS, changes first, invite page.
- [ ] `live-run` A run against a real account.

## Verification

- AWSDEP-001 to AWSDEP-008: `deploy/aws/cdk/test/stack.test.ts`, run by the `gateway-contract` job of the pull request gate with cdk-nag, cfn-lint and shellcheck. No check needs an AWS account.
