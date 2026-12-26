# A sandbox image built in the team's own AWS account

## User intent

A team that sets up its gateway in its own AWS account gets chats that run in
sandboxes there, with nothing more to do. Nobody builds, copies or tags an
image, and no AWS account of Nessa's is involved: the release carries the
files, and the stack makes the image from them in the team's account.

The stack is
[A team gateway in the team's own AWS account](aws-team-gateway.md); what then
launches sandboxes is [the EC2 provider](ec2-sandbox-provider.md).

## Requirements

- **AWSIMG-001**: The stack builds the sandbox image in the account it is made in, with EC2 Image Builder, from Canonical's current Ubuntu 24.04 for arm64 and the archive of the release the gateway runs. The build checks the archive's sha256 before it opens it. Only a stack whose sandboxes run on EC2 and that was given an archive has these resources; without one it makes no image, and its gateway runs sandboxes on EC2 only from an AMI someone tagged and named to the stack by hand.
  Required scenarios: built-in-the-account, the-archive-installs-on-ubuntu
- **AWSIMG-002**: An image has one name, `nessa/sandbox@sha256:<sha256 of the archive>`. The AMI carries it and its deployment as the tags the provider looks for, and the gateway is told the same name. Two teams on one release in one account have two images of that name, and each gateway starts only its own.
  Required scenarios: named-by-its-archive, each-deployment-starts-its-own-image-of-one-release
- **AWSIMG-003**: A release with another archive, or a stack that builds images another way, makes (under a name no other stack or recipe has) a new image beside the old one. The old one is deleted once nothing in the stack names it. The gateway always starts sandboxes from the current image, so no chat needs an older one.
  Required scenarios: a-new-archive-builds-beside-the-old-image
- **AWSIMG-004**: The gateway starts, and changes to another release, only after its image is there.
  Required scenarios: gateway-waits-for-the-image
- **AWSIMG-005**: A build leaves nothing running. The build server is small, sits in a private subnet behind the sandboxes' own firewall, has no key to sign in with, and is ended when the build is done or fails. The image is encrypted, holds none of the files it was made from, and is deleted with the stack. Image Builder's own log of a build stays in the account, in a log group named after the image.
  Required scenarios: nothing-left-of-a-build
- **AWSIMG-006**: Every release publishes the archive and `sandbox-manifest.json`, which holds its sha256 and is signed with the updater key. The app takes an archive only from a manifest signed with that key for the release it sets up. The manifest is a file of its own, because apps already installed refuse a host manifest with a field they don't know. A release from before this has no manifest, and its stack gets no archive.
  Required scenarios: released-and-signed, other-bytes-are-refused, the-signed-sandbox-manifest-names-the-archive, a-sandbox-manifest-of-another-key-version-kind-or-bytes-is-refused
- **AWSIMG-007**: A stack is on a release only when its sandbox archive is that release's too, so a stack made without sandboxes is offered an update that adds them.
  Required scenarios: a-release-with-another-sandbox-archive-or-none-is-another-release
- **AWSIMG-008**: The page of AWSDEP-020 shows the image, what makes it and what it costs to keep. The admin can set how many hours a month chats run in sandboxes; that number changes the estimate only. A region where AWS doesn't list the server a chat starts on is told as having no price.
  Required scenarios: counts-the-stored-image-and-the-hours-of-chats, the-size-a-chat-starts-on

## How it fits together

```mermaid
sequenceDiagram
    participant Release as Nessa release
    participant App as Nessa on the admin's computer
    participant Stack as CloudFormation, team's account
    participant Builder as EC2 Image Builder, team's account
    participant Gateway
    App->>Release: sandbox-manifest.json and its signature
    App->>App: check the signature and the version
    App->>Stack: archive address and sha256
    Stack->>Builder: Ubuntu 24.04 and one install step
    Builder->>Release: download the archive
    Builder->>Builder: check its sha256, install it
    Builder-->>Stack: AMI, tagged with its name
    Stack->>Gateway: start, with that name
    Gateway->>Stack: a chat needs a sandbox: launch its own AMI with that name
```

The parent is Ubuntu because Image Builder supports it on arm64 and not
Debian, which the container image is based on. The programs are built in the
container image's Debian and only need a glibc as new as that one's, which
Ubuntu 24.04 has.

The gateway waits for the image through a reference in its metadata, because
CloudFormation refuses a condition inside `DependsOn`.

## Plan

- [x] `archive` `deploy/sandbox-image/pack.sh` packs what the container image holds; `install.sh` puts it on a machine. Boat's image uses both.
- [x] `stack` `deploy/aws/cdk/lib/sandbox-image.ts`.
- [x] `release` The archive, its manifest and signature in every release.
- [x] `app` The archive goes to the stack; the page shows the image and its price.
- [ ] `live-run` A build in a real account: Image Builder accepts the recipe, how long it takes, and a sandbox boots from the image.

## Verification

- AWSIMG-001 to AWSIMG-005: `deploy/aws/cdk/test/stack.test.ts` reads the released template.
- AWSIMG-001, the install itself: `deploy/sandbox-image/install-test.sh` installs a packed archive on Ubuntu 24.04, for arm64 in `.github/workflows/host-bundle.yml`.
- AWSIMG-002, each deployment's own image: `crates/nessa-sandbox/tests/ec2.rs`.
- AWSIMG-006: `scripts/desktop/sandbox-archive.test.mjs` and `crates/nessa-host-release/tests/release.rs`.
- AWSIMG-007: `crates/nessa-aws-setup/tests/session.rs`.
- AWSIMG-008: `scripts/aws-prices.test.mjs`, `src/desktop/devices/model/aws-costs.test.ts` and `aws-stack.test.ts`.
