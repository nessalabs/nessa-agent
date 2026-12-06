# Nessa on AWS

The machine image a team sandbox boots from is built here (`ami/`), and this
page lists the AWS resources a cell needs. The EC2 sandbox
provider that uses them is `Ec2SandboxProvider` in `crates/nessa-sandbox`; its
rules are in
[sandbox-ec2-key.md](../../docs/state/services/gateway/sandbox-ec2-key.md).

```mermaid
flowchart LR
  person([People]) -->|443| gateway
  subgraph vpc [VPC of the cell]
    subgraph public [Public subnet]
      gateway[Gateway instance<br/>instance role]
      nat[NAT instance]
    end
    subgraph private [Private subnets]
      sandbox[Sandbox instance per team chat<br/>no instance role]
    end
  end
  gateway -->|RunInstances, Stop, Terminate| ec2[(EC2 API)]
  gateway --> rds[(Postgres)]
  gateway --> s3[(Blob bucket)]
  gateway --> kms[(Cell key)]
  sandbox -->|runner dials 443| gateway
  sandbox -->|presigned upload and download| s3
  sandbox --> nat
```

## What a cell needs

The infrastructure of a cell will be a CDK app (one CloudFormation stack per
cell); it is not in the tree yet. This is what the stack has to make for the
EC2 provider, worked out while building it.

| Part | What it is |
| --- | --- |
| Network | A VPC with public and private subnets in at least two zones, a NAT for the private subnets and an S3 gateway endpoint. Sandboxes go in the private subnets. |
| Sandbox security group | Nothing in. Out on TCP 443 to anywhere, and on 53 (UDP and TCP) to the VPC resolver. Its description may not hold an apostrophe: EC2 refuses it. |
| Sandbox launch template | The sandbox security group, metadata service v2 only (`http_tokens = required`, hop limit 1), no instance profile, no key pair. The provider adds the AMI, the instance type, the root disk, one subnet, the user data and the tags. |
| Gateway instance | arm64, in a public subnet with a fixed address, metadata service v2 only, its own security group: 80 and 443 from the public, 443 from the sandbox security group, and a way for an admin to reach it. |
| Store | Postgres with a password AWS manages, TLS required, reachable only from the gateway. |
| Blobs | One bucket: versioned, encrypted with the cell key, TLS only, no public access. The gateway uses the prefix `d_<deployment>/`. |
| Cell key | One KMS key with rotation. It seals the cell's own secrets (the sandbox root CA) and the bucket. |
| Organization key | A second KMS key with rotation. It seals the organization's secrets: connector tokens, model keys, sandbox bootstrap tokens and the deployment's signing key. |
| Audit | A CloudTrail trail, and a cost alarm. |

Tag everything the stack makes with `nessa_deployment` and `nessa_cell`. A
sandbox is told apart from the rest by the tag key `nessa_key`, which only
the provider writes.

### The gateway role

The gateway instance's role, and nothing else, talks to EC2. Condition keys
apply per resource type, so each row is its own statement.

| May | On | Only when |
| --- | --- | --- |
| `ec2:DescribeInstances`, `ec2:DescribeImages` | `*` | |
| `ec2:RunInstances` | `instance/*` | request tag `nessa_deployment` is this deployment; `ec2:LaunchTemplate` is the sandbox template; `ec2:InstanceType` is one of the types in `Ec2Config.sizes` |
| `ec2:RunInstances` | `volume/*` | request tag `nessa_deployment` is this deployment |
| `ec2:RunInstances` | `network-interface/*`, `snapshot/*`, the sandbox security group, the sandbox launch template, the private subnets | |
| `ec2:RunInstances` | `image/*` | resource tag `nessa_deployment` is this deployment (the AMI build writes it) |
| `ec2:CreateTags` | `instance/*`, `volume/*` | `ec2:CreateAction` is `RunInstances` |
| `ec2:StartInstances`, `ec2:StopInstances`, `ec2:TerminateInstances` | `instance/*` | resource tag `nessa_deployment` is this deployment and resource tag `nessa_key` is like `sbx-*` |
| `s3:GetObject`, `s3:PutObject`, `s3:DeleteObject` | the bucket's `d_<deployment>/*` | |
| `s3:ListBucket` | the bucket | `s3:prefix` is like `d_<deployment>/*` |
| `kms:Encrypt`, `kms:Decrypt`, `kms:GenerateDataKey`, `kms:DescribeKey` | the cell key | |
| `kms:Encrypt`, `kms:Decrypt` | the organization key | |
| `secretsmanager:GetSecretValue` | the database password | |

The role needs no `iam:PassRole`, so it cannot give a sandbox a role. The
gateway reads its credentials from the instance role (`InstanceRoleKeys`);
no key is written to a file.

### What the stack hands the provider

| Stack output | Where it goes |
| --- | --- |
| The region | `Ec2Config.region`; the endpoint is `https://ec2.<region>.amazonaws.com` |
| The sandbox launch template id | `Ec2Config.launch_template` |
| The private subnet ids | `Ec2Config.subnets` |
| The blob bucket and prefix | the blob store of the cell |
| The cell key | `NESSA_CELL_KMS_KEY_ID`, and the key of the bucket |
| The organization key | `NESSA_KMS_KEY_ID`, with the region in `NESSA_KMS_REGION` |
| The database endpoint and password secret | the store |
| The gateway's private address | what `NESSA_RUNNER_URL` resolves to for sandboxes |

## The sandbox image

A sandbox instance boots an AMI that holds the same files as the container
image in `deploy/sandbox-image`. `ami/build.sh <region> <deployment> [image repository]` builds it:

```sh
deploy/aws/ami/build.sh us-east-1 acme
```

It needs `packer`, the `aws` CLI and credentials that may run a build
instance. Packer starts an arm64 Debian 12 instance, builds the container
image from the current commit there, copies its files onto the root disk,
installs the boot unit and makes the AMI. The script then tags the AMI
`nessa_image = <repository>@sha256:<image id>` and prints that reference. Set
it as the cell's sandbox image: the provider finds the AMI by that tag, and a
spec whose image has no AMI is refused as not admitted.

Build a new AMI whenever the sandbox image changes. Old AMIs can be
deregistered once no sandbox record names their image.

### How a sandbox boots

1. The provider calls `RunInstances` with the launch template, the AMI, the
   instance type for the spec's size, the root disk, one subnet, the tags and
   the user data. The user data is one `export NAME='value'` line per
   variable, written by the provider, at most 16 KB.
2. `nessa-sandbox-runner.service` runs `nessa-sandbox-boot` as root. It reads
   the user data from the metadata service, evaluates it and replaces itself
   with the runner.
3. The runner sets up its firewall and dials the gateway with its bootstrap
   token.

Turn processes cannot read the user data: the runner's firewall lets their
uids reach only the runner's two loopback ports. cloud-init stays in the image
because it sets up the network and grows the root disk; its own copy of the
user data is readable by root only. The SSH server is disabled.

## Who can read a sandbox's secrets

The user data of a sandbox holds its bootstrap token, the secret values of
its environment and, on a restore, a presigned download address. EC2 keeps it
as the instance's `userData` attribute until the instance is terminated, so
any AWS principal in the account that may call `DescribeInstanceAttribute`
(the AWS `ReadOnlyAccess` policy can) reads it. Treat the account as the
trust boundary: one account per cell, and no broad read-only roles in it.
The gateway role cannot read it.

## What is not here yet

- **Snapshots need the hosted composition.** EC2 has no exec call and a
  sandbox has no instance role, so the provider takes a snapshot through its
  `RunnerArchives` port. The hosted gateway composition must give it the
  runner hub's snapshot call.
- **A live run.** Everything is tested against `FakeEc2`, which knows
  nothing of IAM. The first run against a real account should launch once
  under the gateway role (`RunInstances` with `DryRun=true` is enough) to
  prove the policy, and check what EC2 answers a repeated client token after
  its instance is terminated, with the same user data and with other user
  data. A nightly run needs an AWS account, the
  cell's stack and an AMI built.
- **Wake time.** A wake is a new instance restored from the last snapshot.
  Measure it on the first live run (launch to the runner's hello) before
  choosing sizes; a stopped instance that starts again is not used by the
  controller today.
- **DNS filtering.** Sandboxes resolve through the VPC resolver. A Route 53
  Resolver DNS Firewall rule group would apply to the whole VPC, the gateway
  included, so it is left for a design of its own. The runner's allow list
  already decides which hosts a turn reaches.
- **The CDK app** that makes the stack above.

## Checks

The `gateway-contract` job of the pull request gate checks the Packer
template and lints the scripts.
`crates/nessa-sandbox/tests/ec2.rs` runs `ami/nessa-sandbox-boot` against a
stand-in metadata service.
