# Nessa on AWS

Two things live here: the machine image a team sandbox boots from
(`ami/`) and the AWS resources of one cell (`tofu/`). The EC2 sandbox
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

## What the module makes

`tofu/` is one OpenTofu module for one cell.

| File | What it holds |
| --- | --- |
| `network.tf` | A VPC, public and private subnets in `zone_count` zones, a small NAT instance and an S3 gateway endpoint. |
| `sandbox.tf` | The sandbox security group (nothing in; out on 443 and to the VPC resolver) and the launch template every sandbox shares: metadata service v2 only, hop limit 1, no instance profile. |
| `gateway.tf` | The gateway instance, its address and its role. The role may launch only from the sandbox launch template, into the sandbox subnets and security group, from an image tagged with this deployment, only on the instance types in `sandbox_instance_types`, and only with the `nessa_deployment` tag; it may stop, start and terminate only instances that carry that tag and a sandbox's `nessa_key`. |
| `data.tf` | The cell's KMS key, the blob bucket (versioned, encrypted with the cell key, TLS only) and the Postgres instance with a password AWS manages. |
| `audit.tf` | A CloudTrail trail with its bucket, and a cost alarm when `monthly_budget_usd` is set. |

```sh
cd deploy/aws/tofu
tofu init
tofu apply -var region=us-east-1 -var deployment=acme -var cell=use1
```

Keep the state in a bucket of your own (`tofu init -backend-config=...`); the
module names no backend.

The module does not install the gateway. Set `admin_key_name` and
`admin_ingress_cidrs` to reach the gateway instance over SSH, install the
gateway there as on any host (`nessa service install`), and give it the
outputs below. Without those two variables nobody can log in.

## From outputs to the provider

| Output | Where it goes |
| --- | --- |
| `region` | `Ec2Config.region`; the endpoint is `https://ec2.<region>.amazonaws.com` |
| `sandbox_launch_template` | `Ec2Config.launch_template` |
| `sandbox_subnets` | `Ec2Config.subnets` |
| `blob_bucket`, `blob_prefix` | the blob store of the cell |
| `cell_key` | the KMS key of the cell |
| `database_endpoint`, `database_password_secret` | the store |
| `gateway_address` | the DNS record of the public origin |
| `gateway_private_address` | what `NESSA_RUNNER_URL` resolves to for sandboxes |

The gateway reads its AWS credentials from its instance role
(`InstanceRoleKeys`); no key is written to a file.

## The sandbox image

A sandbox instance boots an AMI that holds the same files as the container
image in `deploy/sandbox-image`. `ami/build.sh` builds it:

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
   the user data. The user data is one JSON document,
   `{"environment": {...}}`, at most 16 KB.
2. `nessa-sandbox-runner.service` runs `nessa-sandbox-boot` as root. It reads
   the user data from the metadata service, exports each variable and
   replaces itself with the runner.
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
  data. A nightly run needs an AWS account, this
  module applied and an AMI built.
- **Wake time.** A wake is a new instance restored from the last snapshot.
  Measure it on the first live run (launch to the runner's hello) before
  choosing sizes; a stopped instance that starts again is not used by the
  controller today.
- **DNS filtering.** Sandboxes resolve through the VPC resolver. A Route 53
  Resolver DNS Firewall rule group would apply to the whole VPC, the gateway
  included, so it is left for a design of its own. The runner's allow list
  already decides which hosts a turn reaches.
- **High availability.** One gateway instance and one NAT instance. Set
  `database_multi_az` for the store.

## Checks

The workflow `AWS deploy files` formats and validates the module and the
Packer template and lints the scripts on every change under `deploy/aws`.
`crates/nessa-sandbox/tests/ec2.rs` runs `ami/nessa-sandbox-boot` against a
stand-in metadata service.
