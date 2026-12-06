# Nessa on AWS

The machine image a team sandbox boots from is built here (`ami/`), and the
stack that makes a cell's AWS resources is in `cdk/`. The EC2 sandbox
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

One CloudFormation stack, named `Nessa`, makes everything a cell needs: the
network, the gateway instance and its role, the sandbox security group and
launch template, Postgres, the blob bucket, the cell key, the user pool and
the audit trail. It is the CDK app in [`cdk/`](cdk/README.md). The gateway
role's statements are in `cdk/lib/gateway-policy.ts`, and the stack's outputs
are what `Ec2Config`, the blob store and the store read.

A sandbox is told apart from the rest by the tag key `nessa_key`, which only
the provider writes. The stack never writes it.

The gateway seals its secrets with two KMS keys that must differ
(`design/features/gateway/deployment-secrets.md`, DSEC-007). The cell key
(`NESSA_CELL_KMS_KEY_ID`) seals the cell's own secrets, such as the sandbox
root CA. The organization key (`NESSA_KMS_KEY_ID`) seals connector tokens,
model keys, sandbox bootstrap tokens and the deployment's signing key. The
region goes in `NESSA_KMS_REGION`, and the gateway role needs `kms:Encrypt`
and `kms:Decrypt` on both. A replica that cannot wrap and open with both
refuses to start.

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

## Checks

The `gateway-contract` job of the pull request gate checks the Packer
template and lints the scripts.
`crates/nessa-sandbox/tests/ec2.rs` runs `ami/nessa-sandbox-boot` against a
stand-in metadata service.
