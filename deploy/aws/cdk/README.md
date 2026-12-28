# The Nessa stack on AWS

One CDK app with one stack, named `Nessa`. It holds everything a team gateway
needs in the team's own AWS account. Nothing about the team is kept anywhere
else. The rules it keeps, and the test for each, are in
[the feature file](../../../design/features/gateway/aws-team-gateway.md).

```mermaid
flowchart LR
  person([People]) -->|443| gateway
  person -->|sign in| pool[(Cognito user pool<br/>invite only, or the<br/>company's own sign-in)]
  subgraph stack [Stack Nessa]
    subgraph vpc [VPC]
      subgraph public [Public subnets]
        gateway[Gateway instance<br/>its own role]
        nat[NAT instance]
      end
      subgraph private [Private subnets]
        sandbox[Sandbox per team chat<br/>no role]
        db[(Postgres)]
      end
    end
    blobs[(Blob bucket)]
    key[(Cell key)]
    pool
    audit[(CloudTrail, flow logs,<br/>cost alarm)]
  end
  gateway --> db
  gateway --> blobs
  gateway --> key
  gateway -->|invite, remove| pool
  gateway -->|RunInstances, Stop, Terminate| sandbox
  sandbox -->|443| gateway
  sandbox --> nat
```

## How it is deployed

The Nessa app deploys this stack for an admin: Add device, Add a cloud, AWS.
It reads `template/nessa.template.json`, which is built into the app, and
sends it to CloudFormation as a change set with the AWS profile the admin
picked, so the admin sees every change before it is applied and needs no Node
or CDK. Each release also publishes that same file as
`nessa-aws.template.json`.

That works because the template stands alone. It has no assets, no Lambda, no
custom resources and needs no CDK bootstrap, and it is small enough to send in
one request (51,200 bytes). The committed file is written without spaces and
is byte for byte what is sent, so its size on disk is the size that counts.
`pnpm test` fails if any of that stops being true.

Everything that differs between teams is a stack parameter:

| Parameter | What it is |
| --- | --- |
| `GatewayAddress` | The name people reach the gateway at. |
| `HostedZoneId` | The Route 53 zone holding that name. With it the stack makes the record. Empty, point the name at the `GatewayPublicAddress` output. |
| `AdminEmail` | The first admin. Cognito emails them a one-time password. With the company's own sign-in they use their company account. |
| `IdentityIssuer`, `IdentityClientId` | [The company's own sign-in](#the-companys-own-sign-in). Both empty, the stack makes a Cognito user pool. |
| `EnterpriseName` | [The enterprise](#an-enterprise-for-several-organizations) this gateway starts. Empty starts none. Needs the company's own sign-in. |
| `NessaVersion`, `BundleUrl`, `BundleSha256` | The release the gateway runs: the host bundle named in that release's signed `host-manifest.json`. The app checks the signature and passes the address and the sha256, and the instance checks the sha256 again. |
| `HostImageId` | The Amazon Linux 2023 x86_64 image for the gateway and the NAT instance. Keep the previous value on an update. |
| `SandboxArchiveUrl`, `SandboxArchiveSha256` | The release's sandbox archive, from its signed `sandbox-manifest.json`. The stack builds the sandbox image from it ([rules](../../../design/features/gateway/aws-sandbox-image.md)). Empty builds none. |
| `SandboxImage` | The image sandboxes start from when the stack builds none: Boat's, or on EC2 an AMI you tagged with that name yourself. |
| `SandboxInstanceTypes` | What the EC2 sandbox provider may launch. The default types are the provider's sizes. |
| `GatewayInstanceType`, `DatabaseInstanceClass`, `DatabaseMultiAz`, `MonthlyBudgetUsd` | Sizes and the cost alarm. |
| `DeploymentId`, `CellId` | Names. The deployment id scopes the gateway's permissions. |

Tag the stack `nessa_deployment=<DeploymentId>` and `nessa_cell=<CellId>` when
creating it. CloudFormation copies stack tags to every resource. The app finds
an existing setup by the stack name and the `nessa_deployment` tag. Turn on
termination protection once the stack exists; the app does both.

By hand:

```sh
aws cloudformation deploy --stack-name Nessa \
  --template-file nessa-aws.template.json \
  --capabilities CAPABILITY_IAM \
  --tags nessa_deployment=nessa nessa_cell=main \
  --parameter-overrides \
    GatewayAddress=team.example.com AdminEmail=you@example.com \
    NessaVersion=0.2.2 BundleUrl=https://... BundleSha256=... \
    HostImageId="$(aws ssm get-parameter --query Parameter.Value --output text \
      --name /aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-x86_64)"
aws cloudformation update-termination-protection --stack-name Nessa \
  --enable-termination-protection
```

## What an update changes

A new release changes `NessaVersion`, `BundleUrl` and `BundleSha256`. They are
in the gateway's user data, so CloudFormation stops and starts the gateway
instance: it is not replaced and keeps its address. The boot script runs on
every boot, installs the release it is told to, and that release's own setup
script restarts the gateway.
People reconnect after about a minute.

`HostImageId` is a plain image id and not a "latest image" lookup, because a
lookup is read again on every update and would replace both instances
whenever Amazon publishes an image.

A release must carry `nessa deployment aws-gateway-setup`. The first one that
does is the first release after 28 December 2026; this stack can't go back to
an older one, because the instance would have no script to set it up with.

## What is kept

The database, both buckets, both keys, the enterprise server's key, the user
pool and the first admin are kept if the stack is deleted, and the database and the pool also refuse
deletion. A team that deletes the stack still has its data.

A stack whose first creation fails is rolled back, and what is kept stays
behind then too. Delete those leftovers by hand before trying again if you do
not want to pay for them.

Deleting the stack ends in `DELETE_FAILED`. The kept database still stands in
the private subnets with its security group, so CloudFormation cannot remove
those or the VPC. Everything else is gone by then. To finish, delete the
database by hand (take a final snapshot) and delete the stack again.

The gateway instance is not kept, and neither instance refuses termination,
so CloudFormation can roll an update back or replace an instance. What the
gateway keeps on its own disk goes with it: the Caddy certificate, which
Caddy asks for again, and the workload certificate, which the boot script
makes again. What a team cares about is in the database and the bucket.

## Secure by default

Each line is held by a test in `test/stack.test.ts`.

- Nothing is public but the gateway's ports 80 and 443, and 8443 in a stack that
  names an enterprise. The database hears
  only the gateway, on 5432. A sandbox hears nothing. No subnet hands out
  public addresses by itself.
- Everything at rest is encrypted: the blobs with the cell key (which
  rotates), the database, every disk and the log bucket. Both buckets refuse
  plain HTTP and public access, and the database requires TLS.
- Every instance and the sandbox launch template take the metadata service
  v2 only. There is no SSH key anywhere.
- One role acts for Nessa, and the test holds its whole policy document.
- Sign-in is by invitation only. Accounts in Cognito have passwords of 12
  characters or more and optional authenticator-app MFA. A company's own
  sign-in keeps its own rules, and only invited emails get in.
- CloudTrail records account activity with log file validation, the VPC
  records refused traffic, and the blob bucket records access. All three go
  to one bucket that is kept.
- The database keeps 7 days of backups and refuses deletion.

## What it costs, and why it is not more

The defaults are the smallest sizes that work, about the price of three small
instances and a small database before sandboxes.

| Choice | Why |
| --- | --- |
| A NAT instance (`t3.micro`), not a NAT gateway | A NAT gateway costs about $33 a month before traffic. The instance is about $8. |
| No load balancer | Caddy on the gateway ends TLS. A load balancer is about $17 a month for one instance behind it. |
| `t3.small` gateway, `db.t4g.micro` database with 20 GB of gp3, one zone | Enough for a small team. Each is a parameter, and `DatabaseMultiAz` adds a standby. |
| An S3 gateway endpoint and no interface endpoints | The gateway endpoint is free and keeps blob traffic off the NAT. Interface endpoints bill by the hour. |
| Logs go to S3, not CloudWatch Logs | S3 storage is a fraction of the ingestion price. Only refused traffic is logged, and the trail records management events only. |
| Lifecycle rules on both buckets | Old object versions go after 30 days, unfinished uploads after 2, logs after a year. |
| Two KMS keys, with S3 bucket keys | The gateway keeps the organization's secrets and the cell's under separate keys, about $1 a month each. Bucket keys cut KMS requests for blobs. |
| Cognito without the paid threat protection add-on | The free tier covers 10,000 people a month. |
| A sandbox runs only while its chat does | The sandbox controller puts an idle chat's sandbox away and wakes it from its last snapshot, so an idle chat costs storage and no instance. Detailed monitoring is off. |
| A cost alarm at $150 a month by default | `MonthlyBudgetUsd` emails the admin at 80%. The first two budgets in an account are free. |

## The gateway role

Only the gateway instance's role acts for Nessa. Sandboxes have no role, and
the role has no `iam:PassRole`, so it cannot give them one. Its statements are
listed in `lib/gateway-policy.ts`, one per row of resource and condition, and
`test/stack.test.ts` holds the exact list, so widening it shows in review.
One statement lets an admin open a session on the gateway with Session
Manager, and no more of Systems Manager than that. There is no SSH key and no
open admin port.

`cdk-nag` (the AWS Solutions rules) runs on every synth and fails it on a
finding. Each finding we accept is acknowledged beside the construct it is
about, with the reason.

## The company's own sign-in

By default the stack makes a Cognito user pool. A company that has Okta,
Microsoft Entra or another OpenID Connect sign-in can use that instead: give
its address as `IdentityIssuer` and the client id of the app registered there
as `IdentityClientId`. The stack then makes nothing in Cognito. Nessa keeps
the list of members, and `AdminEmail` is its first invite. Organizations that
will share one enterprise all use the same address and client id.

At the provider, add Nessa as an app without a secret (a public client with
PKCE) and these return addresses:

- `http://127.0.0.1:27420/callback`
- `https://<GatewayAddress>/?gateway`
- `https://<GatewayAddress>/hosted-return.html`
- `nessa://hosted/callback`

In Microsoft Entra, the first three are for the platform "Single-page
application" (the app and the web window finish the sign-in from a page), and
the last, which the phone uses, is for "Mobile and desktop applications".
Entra takes the `http://127.0.0.1` address only through the app's manifest,
and addresses with a query only in an app without personal accounts. With
that, `nessa login` in a terminal is not expected to work, since it uses the
same address without a page. None of this has been tried on a real tenant yet.

| Provider | `IdentityIssuer` | Also |
| --- | --- | --- |
| Okta | `https://<company>.okta.com` | A native app with the authorization code grant. |
| Microsoft Entra | `https://login.microsoftonline.com/<tenant id>/v2.0` | One tenant only. Add the optional claims `email` and `xms_edov` to the ID token: Entra sends no `email_verified`, and `xms_edov` is its word that the email is verified. |

The provider must say that an email is verified, since an invite is for an
email. Google needs a client secret for this kind of app, so it does not work
here.

## An enterprise for several organizations

Several organizations, each with its own stack, can form one enterprise. The
first one gives `EnterpriseName`, and its instance then runs the enterprise
server beside the gateway, on port 8443 of `GatewayAddress` and in the same
database under names of its own. All of them give the same `IdentityIssuer` and
`IdentityClientId`; the app at the provider needs the return addresses of every
gateway.

1. In the first organization, an admin opens Settings, Organization, and presses
   Start enterprise. They become its admin.
2. On the Enterprise page they invite the next organization and send the invite.
3. An admin there presses Join an enterprise and pastes it.

The enterprise can only be named when the stack is first made. The first invite
is kept in `/var/lib/nessa/enterprise/invite`, and the file is emptied once the
invite is used. To get another one for the same enterprise, delete the file and
restart `nessa-enterprise.service`. The server's key and certificate are made on
the first start and kept in a secret of the stack, because every organization
that joined trusts that certificate.
None of this has been tried on a real account yet.

## What the gateway is handed

The boot script (`lib/boot/gateway-boot.sh`) is the only part of this that is
in the template. It fetches the release, checks its sha256, unpacks it and
runs what the release prints for `nessa deployment aws-gateway-setup`. That is
`lib/boot/gateway-setup.sh`, built into the release, so a release brings its
own setup. The setup script writes `/etc/nessa/gateway.env`
from stack values and runs `nessa server` behind Caddy, which gets the
certificate for `GatewayAddress`. A private hosted zone gives the same name
the gateway's private address inside the VPC, so sandboxes reach the gateway
without leaving the network.

The database password is made by the stack as a Secrets Manager secret that
only the gateway role reads. Nothing rotates it. The gateway's unit reads it
each time it starts, so after changing it by hand, restart the gateway.

CloudFormation does not see the boot script fail. An update is complete for
CloudFormation once the instance has restarted, so the app then asks the
gateway which version it serves and reports an update that did not take.
The answer is the header `x-nessa-release` on `https://<gateway>/health`. The
TLS front adds it. The setup script restarts the gateway first, waits until
the running gateway is the installed release's program and answers `/health`
on the instance, and only then writes the header for that release into the
front's configuration and restarts the front. A 200 with the right header
therefore means the bundle is in place, the name resolves with a
certificate, and a gateway of that release answers behind it. If the gateway
does not come up within twenty minutes the script stops and the front keeps
what it had.
In a stack that names an enterprise, the front serves people as soon as the
gateway answers, but the header waits until the enterprise server runs that
release and listens. The setup script checks this once, each time the
instance starts, and waits for as long as it takes: look again in the app after
the server came up. `journalctl -u nessa-enterprise` says why it does not start.
`/var/log/cloud-init-output.log` on the instance says why.

The outputs name what the hosted gateway and the EC2 sandbox provider read:
`Region`, `SandboxLaunchTemplateId`, `SandboxLaunchTemplateVersion`,
`PrivateSubnetIds`, `BlobBucketName`, `BlobPrefix`, `CellKeyArn`,
`OrganizationKeyArn`,
`DatabaseEndpoint`, `DatabaseSecretArn`, `GatewayPrivateAddress`,
`UserPoolId`, `UserPoolClientId`, `UserPoolIssuer`. The last three are there
only when the stack made the pool.

## Working on it

```sh
cd deploy/aws/cdk
pnpm install --ignore-workspace
pnpm synth      # writes template/nessa.template.json
pnpm test       # cdk-nag, the template checks and the rules' tests
pnpm typecheck
```

Commit the template with the change that causes it. The `gateway-contract` job of the pull request gate
fails when the committed template is stale. `npx cdk diff` works too, with
`cdk.json`.

## Not proven yet

Nothing here has run against a real account. The first live run should check:
the stack creates and updates cleanly; Cognito accepts the loopback callback
on any port; the gateway role can launch a sandbox (`RunInstances` with
`DryRun`); and the hosted gateway starts from `/etc/nessa/gateway.env`, whose
AWS-specific names follow the hosted composition once it lands.
