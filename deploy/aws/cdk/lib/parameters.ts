import { readFileSync } from "node:fs"
import { CfnCondition, CfnParameter, CfnRule, Fn, type Stack } from "aws-cdk-lib"

const companySignIn = JSON.parse(
  readFileSync(
    new URL("../../../../protocol/defaults/company-sign-in.json", import.meta.url),
    "utf8",
  ),
) as Record<
  "issuer" | "clientId" | "enterpriseName",
  { pattern: string; maxLength: number }
>

const spelled = ({ pattern, maxLength }: { pattern: string; maxLength: number }) => ({
  allowedPattern: `^(${pattern})?$`,
  maxLength,
})

export type Parameters = ReturnType<typeof declareParameters>

export function declareParameters(stack: Stack) {
  const text = (id: string, props: ConstructorParameters<typeof CfnParameter>[2]) =>
    new CfnParameter(stack, id, { type: "String", ...props })

  const deploymentId = text("DeploymentId", {
    default: "nessa",
    allowedPattern: "^[a-z0-9]([a-z0-9-]{0,30}[a-z0-9])?$",
    description:
      "The deployment id. It is the nessa_deployment tag on everything here and the scope of the gateway's permissions.",
  })
  const cellId = text("CellId", {
    default: "main",
    allowedPattern: "^[a-z0-9]([a-z0-9-]{0,30}[a-z0-9])?$",
    description: "The cell id.",
  })
  const gatewayAddress = text("GatewayAddress", {
    allowedPattern: "^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$",
    description: "The name people reach the gateway at, such as team.example.com.",
  })
  const hostedZoneId = text("HostedZoneId", {
    default: "",
    allowedPattern: "^(Z[A-Z0-9]+)?$",
    description:
      "The Route 53 hosted zone that holds GatewayAddress. Empty makes no record: point the name at the GatewayPublicAddress output yourself.",
  })
  const adminEmail = text("AdminEmail", {
    allowedPattern: "^[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\\.[A-Za-z0-9-]+)+$",
    description: "The first admin. They get the invitation email and the cost alarm.",
  })
  const identityIssuer = text("IdentityIssuer", {
    default: "",
    ...spelled(companySignIn.issuer),
    description:
      "The company's own OpenID Connect sign-in. Empty makes a sign-in for the team in this account.",
  })
  const identityClientId = text("IdentityClientId", {
    default: "",
    ...spelled(companySignIn.clientId),
    description: "The client id Nessa has there. It has no secret.",
  })
  const enterpriseName = text("EnterpriseName", {
    default: "",
    ...spelled(companySignIn.enterpriseName),
    description:
      "The enterprise this gateway starts for several organizations. Empty starts none. It needs the company's own sign-in.",
  })
  const nessaVersion = text("NessaVersion", {
    allowedPattern: "^[0-9]+\\.[0-9]+\\.[0-9]+(-[0-9A-Za-z.-]+)?$",
    description: "The Nessa release the gateway runs.",
  })
  const bundleUrl = text("BundleUrl", {
    allowedPattern: "^https://[A-Za-z0-9%+./:=_~-]+$",
    description: "Where that release's Linux host bundle is downloaded from.",
  })
  const bundleSha256 = text("BundleSha256", {
    allowedPattern: "^[0-9a-f]{64}$",
    description: "The sha256 of that bundle, from the release's signed host manifest.",
  })
  const hostImageId = new CfnParameter(stack, "HostImageId", {
    type: "AWS::EC2::Image::Id",
    description:
      "The Amazon Linux 2023 x86_64 image the gateway and the NAT instance boot. Keep the previous value on an update so neither is replaced.",
  })
  const gatewayInstanceType = text("GatewayInstanceType", {
    default: "t3.small",
    allowedPattern: "^[a-z0-9]+\\.[a-z0-9]+$",
    description: "The gateway's instance type. It must be x86_64.",
  })
  const sandboxImage = text("SandboxImage", {
    default: "",
    allowedPattern: "^[A-Za-z0-9._/:@-]*$",
    description:
      "What sandboxes start from when this stack builds no image (repository@sha256:id): the Boat snapshot, or on ec2 an AMI tagged with it.",
  })
  const sandboxArchiveUrl = text("SandboxArchiveUrl", {
    default: "",
    allowedPattern: "^(https://[A-Za-z0-9%+./:=_~-]+)?$",
    description:
      "Where that release's sandbox image is downloaded from. Empty builds none, and the gateway runs no sandboxes on ec2.",
  })
  const sandboxArchiveSha256 = text("SandboxArchiveSha256", {
    default: "",
    allowedPattern: "^([0-9a-f]{64})?$",
    description: "Its sha256, from the release's signed sandbox manifest.",
  })
  const sandboxProvider = text("SandboxProvider", {
    default: "ec2",
    allowedValues: ["ec2", "boat"],
    description:
      "Where team sandboxes run: ec2 in this account, or boat with the organization's Boat API key (set it on the gateway with nessa deployment set-boat-key).",
  })
  const sandboxInstanceTypes = new CfnParameter(stack, "SandboxInstanceTypes", {
    type: "CommaDelimitedList",
    default: "c7g.medium,m7g.medium,t4g.small,t4g.medium,t4g.large,t4g.xlarge",
    allowedPattern: "^[a-z0-9.,]+$",
    description: "The instance types the gateway may launch sandboxes on.",
  })
  const databaseInstanceClass = text("DatabaseInstanceClass", {
    default: "db.t4g.micro",
    allowedPattern: "^db\\.[a-z0-9]+\\.[a-z0-9]+$",
    description: "The Postgres instance class.",
  })
  const databaseMultiAz = text("DatabaseMultiAz", {
    default: "false",
    allowedValues: ["true", "false"],
    description: "Keep a standby database in a second zone.",
  })
  const monthlyBudgetUsd = new CfnParameter(stack, "MonthlyBudgetUsd", {
    type: "Number",
    default: 150,
    minValue: 0,
    description:
      "Email AdminEmail when the month's cost passes 80% of this. 0 makes no alarm.",
  })

  const hasHostedZone = new CfnCondition(stack, "HasHostedZone", {
    expression: Fn.conditionNot(Fn.conditionEquals(hostedZoneId.valueAsString, "")),
  })
  const hasBudget = new CfnCondition(stack, "HasBudget", {
    expression: Fn.conditionNot(Fn.conditionEquals(monthlyBudgetUsd.valueAsString, "0")),
  })
  const buildsSandboxImage = new CfnCondition(stack, "BuildsSandboxImage", {
    expression: Fn.conditionAnd(
      Fn.conditionEquals(sandboxProvider.valueAsString, "ec2"),
      Fn.conditionNot(Fn.conditionEquals(sandboxArchiveUrl.valueAsString, "")),
    ),
  })
  const makesSignIn = new CfnCondition(stack, "MakesSignIn", {
    expression: Fn.conditionEquals(identityIssuer.valueAsString, ""),
  })
  const givesIssuer = Fn.conditionNot(
    Fn.conditionEquals(identityIssuer.valueAsString, ""),
  )
  const givesClientId = Fn.conditionNot(
    Fn.conditionEquals(identityClientId.valueAsString, ""),
  )
  new CfnRule(stack, "SignInIsWhole", {
    assertions: [
      {
        assert: Fn.conditionOr(
          Fn.conditionAnd(givesIssuer, givesClientId),
          Fn.conditionNot(Fn.conditionOr(givesIssuer, givesClientId)),
        ),
        assertDescription: "Give both IdentityIssuer and IdentityClientId, or neither.",
      },
    ],
  })
  const namesNoEnterprise = Fn.conditionEquals(enterpriseName.valueAsString, "")
  const runsEnterprise = new CfnCondition(stack, "RunsEnterprise", {
    expression: Fn.conditionNot(namesNoEnterprise),
  })
  new CfnRule(stack, "EnterpriseHasCompanySignIn", {
    assertions: [
      {
        assert: Fn.conditionOr(namesNoEnterprise, givesIssuer),
        assertDescription:
          "An enterprise needs the company's own sign-in: give IdentityIssuer and IdentityClientId.",
      },
    ],
  })
  const isMultiAz = new CfnCondition(stack, "IsMultiAz", {
    expression: Fn.conditionEquals(databaseMultiAz.valueAsString, "true"),
  })

  stack.templateOptions.metadata = {
    "AWS::CloudFormation::Interface": {
      ParameterGroups: [
        {
          Label: { default: "Your team" },
          Parameters: ["GatewayAddress", "HostedZoneId", "AdminEmail"],
        },
        {
          Label: { default: "Sign-in" },
          Parameters: ["IdentityIssuer", "IdentityClientId"],
        },
        { Label: { default: "Enterprise" }, Parameters: ["EnterpriseName"] },
        {
          Label: { default: "Release" },
          Parameters: [
            "NessaVersion",
            "BundleUrl",
            "BundleSha256",
            "SandboxArchiveUrl",
            "SandboxArchiveSha256",
            "HostImageId",
          ],
        },
        {
          Label: { default: "Sandboxes" },
          Parameters: ["SandboxProvider", "SandboxImage", "SandboxInstanceTypes"],
        },
        {
          Label: { default: "Sizes and cost" },
          Parameters: [
            "GatewayInstanceType",
            "DatabaseInstanceClass",
            "DatabaseMultiAz",
            "MonthlyBudgetUsd",
          ],
        },
        { Label: { default: "Names" }, Parameters: ["DeploymentId", "CellId"] },
      ],
    },
  }

  return {
    deploymentId: deploymentId.valueAsString,
    cellId: cellId.valueAsString,
    gatewayAddress: gatewayAddress.valueAsString,
    hostedZoneId: hostedZoneId.valueAsString,
    adminEmail: adminEmail.valueAsString,
    identityIssuer: identityIssuer.valueAsString,
    identityClientId: identityClientId.valueAsString,
    enterpriseName: enterpriseName.valueAsString,
    nessaVersion: nessaVersion.valueAsString,
    bundleUrl: bundleUrl.valueAsString,
    bundleSha256: bundleSha256.valueAsString,
    hostImageId: hostImageId.valueAsString,
    gatewayInstanceType: gatewayInstanceType.valueAsString,
    givenImage: sandboxImage.valueAsString,
    sandboxArchiveUrl: sandboxArchiveUrl.valueAsString,
    sandboxArchiveSha256: sandboxArchiveSha256.valueAsString,
    sandboxProvider: sandboxProvider.valueAsString,
    sandboxInstanceTypes: sandboxInstanceTypes.valueAsList,
    databaseInstanceClass: databaseInstanceClass.valueAsString,
    monthlyBudgetUsd: monthlyBudgetUsd.valueAsNumber,
    hasHostedZone,
    hasBudget,
    makesSignIn,
    runsEnterprise,
    isMultiAz,
    buildsSandboxImage,
  }
}
