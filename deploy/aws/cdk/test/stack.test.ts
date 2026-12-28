import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { nessaApp } from "../lib/app.ts"
import {
  ENTERPRISE_PORT,
  SANDBOX_KEY_TAG,
  STACK_NAME,
  TEMPLATE_BODY_LIMIT_BYTES,
} from "../lib/names.ts"
import { synthesize, TEMPLATE_PATH } from "../lib/template.ts"

const { template, body } = synthesize()
const resources = Object.entries(template.Resources) as [string, any][]
const ofType = (type: string) =>
  resources.filter(([, resource]) => resource.Type === type)
const only = (type: string) => {
  const found = ofType(type)
  assert.equal(found.length, 1, `one ${type}`)
  return found[0][1]
}
const gatewayRole = () => {
  const found = ofType("AWS::IAM::Role").filter(([id]) => id.startsWith("GatewayRole"))
  assert.equal(found.length, 1)
  return found[0][1]
}
const gatewayInstance = () =>
  ofType("AWS::EC2::Instance").find(([id]) => id.startsWith("Gateway"))![1]
const people = () => {
  const [condition, given, otherwise] = gatewayRole().Properties.Policies[1]["Fn::If"]
  assert.equal(condition, "MakesSignIn")
  assert.deepEqual(otherwise, { Ref: "AWS::NoValue" })
  return given.PolicyDocument.Statement as any[]
}
const statements = () =>
  [...gatewayRole().Properties.Policies[0].PolicyDocument.Statement, ...people()] as any[]
const bootScript = readFileSync(
  new URL("../lib/boot/gateway-boot.sh", import.meta.url),
  "utf8",
)
const setupScript = readFileSync(
  new URL("../lib/boot/gateway-setup.sh", import.meta.url),
  "utf8",
)

test("[AWSDEP-001|test|committed-template-current] the committed template is what the app synthesizes", () => {
  assert.equal(readFileSync(TEMPLATE_PATH, "utf8"), body)
})

test("[AWSDEP-001|test|fits-one-request] the template fits in one CloudFormation request", () => {
  const published = readFileSync(TEMPLATE_PATH).byteLength
  assert.ok(published <= TEMPLATE_BODY_LIMIT_BYTES, `${published} bytes`)
})

test("[AWSDEP-001|test|one-stack] there is one stack, named Nessa, with termination protection", () => {
  const { app, stack } = nessaApp()
  assert.deepEqual(
    app.node.children.map((child) => child.node.id).filter((id) => id !== "Tree"),
    [STACK_NAME],
  )
  assert.equal(stack.stackName, STACK_NAME)
  assert.equal(stack.terminationProtection, true)
})

test("[AWSDEP-002|test|kept-on-delete] what holds a team's data is kept when the stack is deleted", () => {
  const kept = [
    "AWS::RDS::DBInstance",
    "AWS::S3::Bucket",
    "AWS::KMS::Key",
    "AWS::Cognito::UserPool",
    "AWS::Cognito::UserPoolUser",
    "AWS::SecretsManager::Secret",
  ]
  for (const type of kept) {
    const found = ofType(type)
    assert.ok(found.length > 0, type)
    for (const [id, resource] of found) {
      assert.equal(resource.DeletionPolicy, "Retain", id)
      assert.equal(resource.UpdateReplacePolicy, "Retain", id)
    }
  }
  assert.equal(only("AWS::RDS::DBInstance").Properties.DeletionProtection, true)
  assert.equal(only("AWS::Cognito::UserPool").Properties.DeletionProtection, "ACTIVE")
})

test("[AWSDEP-003|test|exact-statements] the gateway role holds exactly these statements", () => {
  assert.deepEqual(
    { Version: "2012-10-17", Statement: statements() },
    JSON.parse(readFileSync(new URL("./gateway-policy.json", import.meta.url), "utf8")),
  )
  assert.equal(gatewayRole().Properties.Policies.length, 3)
  assert.equal(gatewayRole().Properties.ManagedPolicyArns, undefined)
})

test("[AWSDEP-003|test|no-wildcard-actions] no statement allows an action by wildcard, and only reads and session channels take every resource", () => {
  for (const statement of statements()) {
    assert.equal(statement.Effect, "Allow")
    for (const action of [statement.Action].flat()) {
      assert.ok(!action.includes("*"), action)
      assert.notEqual(action, "iam:PassRole")
    }
    if ([statement.Resource].flat().includes("*")) {
      assert.ok(
        ["ReadInstancesAndImages", "LetAnAdminOpenASession"].includes(statement.Sid),
      )
    }
  }
})

test("[AWSDEP-003|test|held-to-deployment] a launch and a stop are held to this deployment", () => {
  const bySid = Object.fromEntries(
    statements().map((statement) => [statement.Sid, statement]),
  )
  const deployment = { Ref: "DeploymentId" }
  const launch = bySid.LaunchTaggedSandboxesFromTheTemplate.Condition
  assert.deepEqual(launch.StringEquals["aws:RequestTag/nessa_deployment"], deployment)
  assert.deepEqual(launch.StringEquals["ec2:InstanceType"], {
    Ref: "SandboxInstanceTypes",
  })
  assert.ok(launch.ArnEquals["ec2:LaunchTemplate"])
  assert.deepEqual(
    bySid.LaunchTaggedSandboxDisks.Condition.StringEquals[
      "aws:RequestTag/nessa_deployment"
    ],
    deployment,
  )
  assert.deepEqual(
    bySid.LaunchOnlyThisDeploymentsImages.Condition.StringEquals[
      "ec2:ResourceTag/nessa_deployment"
    ],
    deployment,
  )
  assert.deepEqual(bySid.TagOnlyWhatALaunchMakes.Condition, {
    StringEquals: { "ec2:CreateAction": "RunInstances" },
  })
  assert.deepEqual(bySid.ChangeOnlyThisDeploymentsSandboxes.Condition, {
    StringEquals: { "ec2:ResourceTag/nessa_deployment": deployment },
    StringLike: { "ec2:ResourceTag/nessa_key": "sbx-*" },
  })
  assert.deepEqual(bySid.ListThisDeploymentsBlobs.Condition.StringLike["s3:prefix"], {
    "Fn::Join": ["", ["d_", deployment, "/*"]],
  })
})

test("[AWSDEP-004|test|provider-owns-the-launch] the sandbox launch template leaves the image, size, subnet, user data and role to the provider", () => {
  const sandbox = ofType("AWS::EC2::LaunchTemplate").filter(([id]) =>
    id.startsWith("Sandboxes"),
  )
  assert.equal(sandbox.length, 1)
  const data = sandbox[0][1].Properties.LaunchTemplateData
  for (const left of [
    "ImageId",
    "InstanceType",
    "UserData",
    "IamInstanceProfile",
    "NetworkInterfaces",
    "KeyName",
  ]) {
    assert.equal(data[left], undefined, left)
  }
  assert.deepEqual(data.MetadataOptions, {
    HttpEndpoint: "enabled",
    HttpPutResponseHopLimit: 1,
    HttpTokens: "required",
    InstanceMetadataTags: "disabled",
  })
  assert.equal(data.SecurityGroupIds.length, 1)
})

test("[AWSDEP-004|test|nothing-reaches-in] nothing reaches into a sandbox, and its description is one EC2 accepts", () => {
  const groups = ofType("AWS::EC2::SecurityGroup").filter(([id]) =>
    id.startsWith("Sandboxes"),
  )
  assert.equal(groups.length, 1)
  const group = groups[0][1].Properties
  assert.equal(group.SecurityGroupIngress, undefined)
  assert.ok(!group.GroupDescription.includes("'"))
  assert.deepEqual(
    group.SecurityGroupEgress.map((rule: any) => [
      rule.IpProtocol,
      rule.FromPort,
      rule.CidrIp,
    ]),
    [
      ["tcp", 443, "0.0.0.0/0"],
      ["udp", 53, "10.42.0.0/16"],
      ["tcp", 53, "10.42.0.0/16"],
    ],
  )
  const into = ofType("AWS::EC2::SecurityGroupIngress").filter(([, rule]) =>
    JSON.stringify(rule.Properties.GroupId).includes(groups[0][0]),
  )
  assert.deepEqual(into, [])
})

test("[AWSDEP-004|test|never-marks-a-sandbox] the stack never writes the tag that marks a sandbox", () => {
  assert.ok(!JSON.stringify(template).includes(`"${SANDBOX_KEY_TAG}"`))
})

test("[AWSDEP-005|test|invite-only] only invited people can sign in", () => {
  const pool = only("AWS::Cognito::UserPool").Properties
  assert.equal(pool.AdminCreateUserConfig.AllowAdminCreateUserOnly, true)
  assert.deepEqual(pool.UsernameAttributes, ["email"])
  const client = only("AWS::Cognito::UserPoolClient").Properties
  assert.equal(client.GenerateSecret, false)
  assert.deepEqual(client.AllowedOAuthFlows, ["code"])
  assert.deepEqual(client.AllowedOAuthScopes, ["openid", "email", "profile"])
  assert.deepEqual(client.ExplicitAuthFlows, ["ALLOW_REFRESH_TOKEN_AUTH"])
  assert.deepEqual(client.SupportedIdentityProviders, ["COGNITO"])
  const hostedReturn = JSON.parse(
    readFileSync(
      new URL(
        "../../../../protocol/defaults/hosted-sign-in-return.json",
        import.meta.url,
      ),
      "utf8",
    ),
  ) as { loopbackHost: string; loopbackPort: number; callbackPath: string }
  assert.deepEqual(client.CallbackURLs, [
    `http://${hostedReturn.loopbackHost}:${hostedReturn.loopbackPort}${hostedReturn.callbackPath}`,
    { "Fn::Join": ["", ["https://", { Ref: "GatewayAddress" }, "/?gateway"]] },
    { "Fn::Join": ["", ["https://", { Ref: "GatewayAddress" }, "/hosted-return.html"]] },
    "nessa://hosted/callback",
  ])
  assert.ok(!client.CallbackURLs.includes("http://127.0.0.1/callback"))
  assert.equal(only("AWS::Cognito::UserPoolGroup").Properties.GroupName, "admins")
  assert.deepEqual(only("AWS::Cognito::UserPoolUser").Properties.Username, {
    Ref: "AdminEmail",
  })
})

test("[AWSDEP-006|test|image-kept] the gateway and the NAT instance are hardened and keep their image across updates", () => {
  const instances = ofType("AWS::EC2::Instance")
  assert.equal(instances.length, 2)
  for (const [id, instance] of instances) {
    assert.deepEqual(instance.Properties.ImageId, { Ref: "HostImageId" }, id)
    assert.equal(instance.Properties.DisableApiTermination, undefined, id)
    assert.equal(instance.Properties.BlockDeviceMappings[0].Ebs.Encrypted, true, id)
    assert.equal(instance.Properties.KeyName, undefined, id)
  }
  assert.equal(template.Parameters.HostImageId.Type, "AWS::EC2::Image::Id")
})

test("[AWSDEP-006|test|boots-the-named-release] the gateway's boot script fits in user data and runs on every boot", () => {
  const [, gateway] = ofType("AWS::EC2::Instance").find(([id]) =>
    id.startsWith("Gateway"),
  )!
  const leaves: string[] = []
  const collect = (value: unknown): void => {
    if (typeof value === "string") leaves.push(value)
    else if (Array.isArray(value)) value.forEach(collect)
    else if (value && typeof value === "object") Object.values(value).forEach(collect)
  }
  collect(gateway.Properties.UserData)
  const literal = leaves.join("")
  assert.ok(literal.length < 4_000, `${literal.length} bytes before values`)
  assert.ok(literal.includes("[scripts-user, always]"))
  assert.ok(literal.includes("sha256sum --check"))
})

test("[AWSDEP-024|test|setup-comes-with-the-release] the template installs the release it checked, and that release's own script sets the machine up", () => {
  const steps = [
    '$work/bundle.tar.zst" | sha256sum --check --status\n',
    'ln -sfn "/opt/nessa/$NESSA_VERSION" /opt/nessa/current\n',
    "/opt/nessa/current/nessa deployment aws-gateway-setup > /opt/nessa/gateway-setup\n",
    "bash /opt/nessa/gateway-setup\n",
  ].map((step) => bootScript.indexOf(step))
  assert.ok(
    steps.every((at) => at >= 0),
    JSON.stringify(steps),
  )
  assert.deepEqual(
    steps,
    [...steps].sort((a, b) => a - b),
  )
  assert.ok(bootScript.startsWith("set -euo pipefail\n"))
  assert.ok(!body.includes("switch_front"))
})

function identitySettings(provider: string) {
  const found = setupScript.match(/^identity_settings\(\) \{\n[\s\S]*?\n\}(?=\n\n)/m)
  assert.ok(found, "identity_settings is in the setup script")
  const run = spawnSync(
    "bash",
    ["-c", `set -euo pipefail\n${found[0]}\nidentity_settings\n`],
    {
      env: {
        PATH: process.env.PATH,
        NESSA_IDENTITY_PROVIDER: provider,
        NESSA_IDENTITY_ISSUER: "https://login.example.com",
        NESSA_IDENTITY_CLIENT_ID: "nessa-app",
        NESSA_IDENTITY_USER_POOL_ID: provider === "cognito" ? "eu-west-1_Ab1" : "",
        NESSA_IDENTITY_ADMIN_ROLE: "admins",
        NESSA_ADMIN_EMAIL: "ada@example.com",
      },
      encoding: "utf8",
    },
  )
  return { status: run.status, lines: run.stdout.split("\n").filter(Boolean) }
}

test("[AWSDEP-023|test|the-gateway-is-told-one-sign-in] the gateway is told the pool's settings or the company's, never both", () => {
  const shared = [
    "NESSA_IDENTITY_ISSUER=https://login.example.com",
    "NESSA_IDENTITY_CLIENT_ID=nessa-app",
  ]
  assert.deepEqual(identitySettings("cognito"), {
    status: 0,
    lines: [
      "NESSA_IDENTITY_PROVIDER=cognito",
      ...shared,
      "NESSA_IDENTITY_USER_POOL_ID=eu-west-1_Ab1",
      "NESSA_IDENTITY_ADMIN_ROLE=admins",
    ],
  })
  assert.deepEqual(identitySettings("oidc"), {
    status: 0,
    lines: [
      "NESSA_IDENTITY_PROVIDER=oidc",
      ...shared,
      "NESSA_IDENTITY_MEMBERS=roster",
      "NESSA_IDENTITY_FIRST_ADMIN=ada@example.com",
    ],
  })
  assert.notEqual(identitySettings("other").status, 0)
  assert.ok(setupScript.includes("\nidentity_settings >> /etc/nessa/gateway.env\n"))
  assert.equal(setupScript.match(/NESSA_IDENTITY_PROVIDER=/g)?.length, 1)
})

function setupFunction(name: string): string {
  const found = setupScript.match(
    new RegExp(`^${name}\\(\\) \\{\\n[\\s\\S]*?\\n\\}(?=\\n\\n)`, "m"),
  )
  assert.ok(found, `${name} is in the setup script`)
  return found[0]
}

const installed = (path: string) => {
  const [, text] = setupScript.split(new RegExp(`^cat > ${path} <<'\\w+'\\n`, "m"))
  assert.ok(text, `${path} is written by the setup script`)
  return text.slice(0, text.search(/^(SCRIPT|UNIT)$/m))
}

test("[AWSDEP-025|test|the-enterprise-has-its-own-place] the enterprise server shares the database and nothing else with the gateway", () => {
  const run = spawnSync(
    "bash",
    [
      "-c",
      `set -euo pipefail\n${setupFunction("enterprise_settings")}\nenterprise_settings`,
    ],
    {
      env: {
        PATH: process.env.PATH,
        NESSA_DEPLOYMENT_ID: "abc",
        NESSA_ENTERPRISE_PORT: "8443",
        NESSA_GATEWAY_ADDRESS: "team.example.com",
      },
      encoding: "utf8",
    },
  )
  assert.deepEqual(run.stdout.trim().split("\n"), [
    "NESSA_PORT=7421",
    "NESSA_DEPLOYMENT_ID=abc-enterprise",
    "NESSA_DATA_DIR=/var/lib/nessa/enterprise/data",
    "NESSA_WORKLOAD_IDENTITY_DIR=/var/lib/nessa/enterprise/identity",
    "NESSA_ENTERPRISE_LISTEN=0.0.0.0:8443",
    "NESSA_ENTERPRISE_PUBLIC_ORIGIN=https://team.example.com:8443",
  ])
  const unit = installed("/etc/systemd/system/nessa-enterprise.service")
  const steps = [
    "EnvironmentFile=/etc/nessa/gateway.env",
    "EnvironmentFile=/etc/nessa/enterprise.env",
    "ExecStartPre=/opt/nessa/database-env",
    "ExecStartPre=/opt/nessa/enterprise-identity",
    "ExecStartPre=/opt/nessa/current/nessa deployment check",
    "ExecStartPre=/opt/nessa/enterprise-found",
    "ExecStart=/opt/nessa/current/nessa enterprise serve",
  ].map((step) => unit.indexOf(step))
  assert.ok(!steps.includes(-1), JSON.stringify(steps))
  assert.deepEqual(
    steps,
    [...steps].sort((a, b) => a - b),
  )
  assert.ok(unit.includes("RuntimeDirectory=nessa-enterprise\n"))
  assert.ok(unit.includes("KillSignal=SIGINT\n"))
})

test("[AWSDEP-025|test|a-certificate-of-its-own] the enterprise's certificate names the gateway's address, is made once and outlives the instance, and the root's key is not kept", () => {
  const room = mkdtempSync(join(tmpdir(), "nessa-enterprise-"))
  const at = (name: string) => join(room, name)
  writeFileSync(
    at("stack.env"),
    "NESSA_AWS_REGION='r'\nNESSA_ENTERPRISE_IDENTITY_SECRET_ARN='s'\nNESSA_GATEWAY_ADDRESS='team.example.com'\nNESSA_DEPLOYMENT_ID='abc'\n",
  )
  writeFileSync(
    at("aws"),
    `#!/bin/bash
[ ! -e "${room}/refuses" ] || { echo "ThrottlingException" >&2; exit 254; }
case "$2" in
  get-secret-value)
    [ -e "${room}/secret" ] || { echo "ResourceNotFoundException" >&2; exit 254; }
    cat "${room}/secret"; echo ;;
  put-secret-value) cp "\${4#file://}" "${room}/secret" ;;
esac
`,
    { mode: 0o755 },
  )
  mkdirSync(at("tmp"))
  const bash = (script: string) =>
    spawnSync("bash", ["-c", script], {
      env: { PATH: `${room}:${process.env.PATH}`, TMPDIR: at("tmp") },
      encoding: "utf8",
    })
  const start = (instance: string) => {
    mkdirSync(at(instance), { recursive: true })
    const made = bash(
      installed("/opt/nessa/enterprise-identity")
        .replaceAll("/var/lib/nessa/enterprise/identity", at(instance))
        .replaceAll("/etc/nessa/", `${room}/`),
    )
    assert.deepEqual(readdirSync(at("tmp")), [])
    return made
  }
  try {
    const made = start("first")
    assert.equal(made.status, 0, made.stderr)
    assert.deepEqual(readdirSync(at("first")).sort(), ["ca.pem", "cert.pem", "key.pem"])
    assert.equal(statSync(at("first/key.pem")).mode & 0o777, 0o600)
    const certificate = readFileSync(at("first/cert.pem"), "utf8")
    assert.equal(certificate.match(/BEGIN CERTIFICATE/g)?.length, 2)
    for (const name of ["team.example.com", "abc-enterprise.replicas.nessa.internal"]) {
      const checked = bash(
        `openssl verify -CAfile ${at("first/ca.pem")} -verify_hostname ${name} ${at("first/cert.pem")}`,
      )
      assert.equal(checked.status, 0, `${name}: ${checked.stderr}`)
    }
    assert.equal(start("replaced").status, 0)
    for (const file of ["ca.pem", "cert.pem", "key.pem"])
      assert.equal(
        readFileSync(at(`replaced/${file}`), "utf8"),
        readFileSync(at(`first/${file}`), "utf8"),
      )
    writeFileSync(at("refuses"), "")
    assert.notEqual(start("while-aws-refuses").status, 0)
    assert.deepEqual(readdirSync(at("while-aws-refuses")), [])
  } finally {
    rmSync(room, { recursive: true })
  }
  const [, given, otherwise] = gatewayRole().Properties.Policies[2]["Fn::If"]
  assert.deepEqual(otherwise, { Ref: "AWS::NoValue" })
  const [[secret, resource]] = ofType("AWS::SecretsManager::Secret").filter(
    ([, each]) => each.Condition === "RunsEnterprise",
  )
  assert.deepEqual(Object.keys(resource.Properties).sort(), ["Description"])
  assert.deepEqual(given.PolicyDocument.Statement, [
    {
      Sid: "KeepTheEnterpriseIdentity",
      Effect: "Allow",
      Action: ["secretsmanager:GetSecretValue", "secretsmanager:PutSecretValue"],
      Resource: { Ref: secret },
    },
  ])
})

test("[AWSDEP-025|test|one-first-invite] the enterprise is made once and its invite is kept for the gateway, whatever its name", () => {
  const room = mkdtempSync(join(tmpdir(), "nessa-found-"))
  const address = `${"team".repeat(15)}.example.com`
  const name = 'Acme & "Co" $HOME `id`'
  writeFileSync(join(room, "enterprise-name"), name)
  writeFileSync(
    join(room, "nessa"),
    `#!/bin/bash
printf '%s\\n' "$@" >> "${room}/asked"
[ ! -e "${room}/broken" ] || { echo '{'; exit 1; }
echo '{"enterprise":"e","revision":1,"invite":{"token":"nessa-invite-1"}}'
`,
    { mode: 0o755 },
  )
  const script = installed("/opt/nessa/enterprise-found")
    .replaceAll("/var/lib/nessa/enterprise/", `${room}/`)
    .replaceAll("/etc/nessa/", `${room}/`)
    .replaceAll("/opt/nessa/current/", `${room}/`)
  const run = () =>
    spawnSync("bash", ["-c", script], {
      env: {
        PATH: process.env.PATH,
        NESSA_DEPLOYMENT_ID: "abc-enterprise",
        NESSA_PUBLIC_ORIGIN: `https://${address}`,
        NESSA_IDENTITY_ISSUER: "https://login.example.com",
        NESSA_IDENTITY_CLIENT_ID: "nessa-app",
      },
      encoding: "utf8",
    })
  try {
    writeFileSync(join(room, "broken"), "")
    assert.notEqual(run().status, 0)
    assert.deepEqual(readdirSync(room).sort(), [
      "asked",
      "broken",
      "enterprise-name",
      "nessa",
    ])
    rmSync(join(room, "broken"))
    rmSync(join(room, "asked"))
    for (const each of [run(), run()]) assert.equal(each.status, 0, each.stderr)
    assert.equal(readFileSync(join(room, "invite"), "utf8"), "nessa-invite-1")
    assert.deepEqual(readFileSync(join(room, "asked"), "utf8").trim().split("\n"), [
      "enterprise",
      "found",
      "--if-absent",
      "--id",
      "abc-enterprise",
      "--name",
      name,
      "--issuer",
      "https://login.example.com",
      "--client",
      "nessa-app",
      "--membership",
      "roster",
      "--first-organization-name",
      address.slice(0, 64),
      "--invite-ttl-secs",
      "31536000",
    ])
    const asks = () => readFileSync(join(room, "asked"), "utf8").split("found").length - 1
    const old = Date.now() / 1000 - 366 * 86_400
    utimesSync(join(room, "invite"), old, old)
    assert.equal(run().status, 0)
    assert.equal(asks(), 2, "an expired invite is made again")
    writeFileSync(join(room, "invite"), "")
    utimesSync(join(room, "invite"), old, old)
    assert.equal(run().status, 0)
    assert.equal(asks(), 2, "a used one is not")
  } finally {
    rmSync(room, { recursive: true })
  }
})

test("[AWSDEP-023|test|a-companys-sign-in-makes-no-pool] with the company's sign-in nothing of Cognito is made, allowed or answered", () => {
  assert.deepEqual(template.Conditions.MakesSignIn, {
    "Fn::Equals": [{ Ref: "IdentityIssuer" }, ""],
  })
  const conditional = resources
    .filter(([, resource]) => resource.Condition === "MakesSignIn")
    .map(([id]) => id)
  assert.deepEqual(
    conditional,
    resources
      .filter(([, resource]) => resource.Type.startsWith("AWS::Cognito::"))
      .map(([id]) => id),
  )
  assert.equal(conditional.length, 6)
  assert.deepEqual(
    people().map((statement) => statement.Sid),
    ["InviteAndRemovePeople"],
  )
  const always = JSON.stringify(gatewayRole().Properties.Policies[0])
  assert.ok(!always.includes("cognito"))

  const without = (value: any): any => {
    if (Array.isArray(value)) return value.map(without)
    if (value === null || typeof value !== "object") return value
    const chosen = value["Fn::If"]
    if (chosen?.[0] === "MakesSignIn") return without(chosen[2])
    return Object.fromEntries(
      Object.entries(value).map(([key, each]) => [key, without(each)]),
    )
  }
  const left = JSON.stringify([
    resources
      .filter(([id]) => !conditional.includes(id))
      .map(([, each]) => without(each)),
    Object.values(template.Outputs as Record<string, any>)
      .filter((output) => output.Condition !== "MakesSignIn")
      .map(without),
  ])
  for (const id of conditional) assert.ok(!left.includes(id), id)
  assert.deepEqual(
    Object.entries(template.Outputs as Record<string, any>)
      .filter(([, output]) => output.Condition === "MakesSignIn")
      .map(([name]) => name)
      .sort(),
    ["UserPoolClientId", "UserPoolDomain", "UserPoolId", "UserPoolIssuer"],
  )
})

test("[AWSDEP-023|test|half-a-sign-in-is-refused] the stack takes the address and the client id together or not at all", () => {
  assert.equal(template.Parameters.IdentityIssuer.Default, "")
  assert.equal(template.Parameters.IdentityClientId.Default, "")
  const holds = (value: any, given: Record<string, string>): any => {
    if (typeof value === "string") return value
    const [[kind, inner]] = Object.entries(value) as [string, any][]
    if (kind === "Ref") return given[inner]
    const each = inner.map((one: any) => holds(one, given))
    if (kind === "Fn::Equals") return each[0] === each[1]
    if (kind === "Fn::Not") return !each[0]
    if (kind === "Fn::And") return each.every(Boolean)
    assert.equal(kind, "Fn::Or")
    return each.some(Boolean)
  }
  const takes = (IdentityIssuer: string, IdentityClientId: string) =>
    holds(template.Rules.SignInIsWhole.Assertions[0].Assert, {
      IdentityIssuer,
      IdentityClientId,
    })
  assert.equal(takes("", ""), true)
  assert.equal(takes("https://login.example.com", "nessa"), true)
  assert.equal(takes("https://login.example.com", ""), false)
  assert.equal(takes("", "nessa"), false)
})

function sandboxSettings(image: string, compute = "ec2"): string[] {
  const found = setupScript.match(/^sandbox_settings\(\) \{\n[\s\S]*?\n\}(?=\n\n)/m)
  assert.ok(found, "sandbox_settings is in the boot script")
  const run = spawnSync(
    "bash",
    ["-c", `set -euo pipefail\n${found[0]}\nsandbox_settings\n`],
    {
      env: {
        PATH: process.env.PATH,
        NESSA_SANDBOX_IMAGE: image,
        NESSA_AWS_REGION: "eu-west-1",
        NESSA_SANDBOX_LAUNCH_TEMPLATE: "lt-1",
        NESSA_SANDBOX_LAUNCH_TEMPLATE_VERSION: "3",
        NESSA_SANDBOX_SUBNETS: "subnet-a,subnet-b",
        NESSA_SANDBOX_INSTANCE_TYPES: "t4g.small",
        NESSA_SANDBOX_COMPUTE: compute,
      },
      encoding: "utf8",
    },
  )
  assert.equal(run.status, 0, run.stderr)
  return run.stdout.split("\n").filter(Boolean)
}

test("[AWSDEP-006|test|no-sandboxes-without-an-image] the gateway is told to run sandboxes only once there is an image to run", () => {
  assert.deepEqual(sandboxSettings(""), [])
  const image = `nessa/sandbox@sha256:${"0".repeat(64)}`
  assert.deepEqual(sandboxSettings(image), [
    "NESSA_SANDBOX_PROVIDER=ec2",
    "NESSA_EC2_REGION=eu-west-1",
    "NESSA_EC2_LAUNCH_TEMPLATE=lt-1",
    "NESSA_EC2_LAUNCH_TEMPLATE_VERSION=3",
    "NESSA_EC2_SUBNETS=subnet-a,subnet-b",
    "NESSA_EC2_INSTANCE_TYPES=t4g.small",
    `NESSA_SANDBOX_IMAGE=${image}`,
  ])
  assert.deepEqual(sandboxSettings(image, "boat"), [
    "NESSA_SANDBOX_PROVIDER=boat",
    `NESSA_SANDBOX_IMAGE=${image}`,
  ])
  assert.deepEqual(sandboxSettings("", "boat"), [])
  assert.equal(setupScript.match(/NESSA_SANDBOX_PROVIDER=/g)?.length, 1)
  assert.ok(/^NESSA_BLOB_REGION=\$NESSA_AWS_REGION$/m.test(setupScript))
  assert.ok(setupScript.includes("\nsandbox_settings >> /etc/nessa/gateway.env\n"))
  assert.ok(/^NESSA_BLOB_PREFIX=d_\$NESSA_DEPLOYMENT_ID\/$/m.test(setupScript))
})

test("[AWSDEP-006|test|checks-the-database-before-it-starts] the gateway starts only after its database is checked against the release", () => {
  const unit = setupScript.slice(setupScript.indexOf("nessa-gateway.service <<"))
  const steps = [
    "ExecStartPre=/opt/nessa/database-env\n",
    "ExecStartPre=/opt/nessa/current/nessa deployment check\n",
    "ExecStart=/opt/nessa/current/nessa server ",
  ].map((step) => unit.indexOf(step))
  assert.ok(
    steps.every((at) => at >= 0),
    JSON.stringify(steps),
  )
  assert.deepEqual(
    steps,
    [...steps].sort((a, b) => a - b),
  )
  assert.ok(!setupScript.includes("--provision-local"))
  assert.ok(!setupScript.includes("auth init"))
})

function sandboxRoot(provider: string, refusals = 0) {
  const found = setupScript.match(
    /^cat > \/opt\/nessa\/sandbox-root <<'SCRIPT'\n([\s\S]*?)\nSCRIPT$/m,
  )
  assert.ok(found, "the sandbox root step is in the boot script")
  const run = mkdtempSync(join(tmpdir(), "nessa-root-"))
  const nessa = join(run, "nessa")
  writeFileSync(
    nessa,
    `#!/bin/bash
echo "$*" >> "${run}/asked"
openssl x509 -in "$4" -noout -text > "${run}/root" 2>&1
openssl pkey -in "$6" -noout && head -1 "$6" > "${run}/key"
(stat -c %a "$6" 2>/dev/null || stat -f %Lp "$6") > "${run}/mode"
[ "$(wc -l < "${run}/asked")" -gt ${refusals} ]
`,
    { mode: 0o755 },
  )
  writeFileSync(join(run, "sleep"), `#!/bin/bash\necho "$1" >> "${run}/slept"\n`, {
    mode: 0o755,
  })
  const step = spawnSync(
    "bash",
    ["-c", found[1].replaceAll("/opt/nessa/current/nessa", nessa)],
    {
      env: {
        PATH: `${run}:${process.env.PATH}`,
        RUNTIME_DIRECTORY: run,
        ...(provider ? { NESSA_SANDBOX_PROVIDER: provider } : {}),
      },
      encoding: "utf8",
    },
  )
  const read = (name: string) =>
    existsSync(join(run, name)) ? readFileSync(join(run, name), "utf8").trim() : undefined
  const asked = read("asked")?.split("\n") ?? []
  return {
    status: step.status,
    asked,
    waited: read("slept")?.split("\n").length ?? 0,
    root: read("root"),
    key: read("key"),
    mode: read("mode"),
    left: readdirSync(run).filter((name) => name.startsWith("sandbox-root.")),
  }
}

test("[AWSDEP-006|test|brings-in-a-sandbox-root-before-it-starts] a gateway told to run sandboxes makes a root and imports it, once, before it starts", () => {
  assert.deepEqual(sandboxRoot(""), {
    status: 0,
    asked: [],
    waited: 0,
    root: undefined,
    key: undefined,
    mode: undefined,
    left: [],
  })
  const made = sandboxRoot("ec2")
  assert.equal(made.status, 0)
  assert.equal(made.asked.length, 1)
  assert.match(
    made.asked[0],
    /^deployment import-sandbox-ca --cert \S+\/root\.pem --key \S+\/root\.key --if-absent$/,
  )
  assert.match(made.root ?? "", /CA:TRUE, pathlen:0/)
  assert.match(made.root ?? "", /Certificate Sign/)
  assert.equal(made.key, "-----BEGIN PRIVATE KEY-----")
  assert.equal(made.mode, "600")
  assert.deepEqual(made.left, [], "the key does not outlive the step")

  const late = sandboxRoot("ec2", 2)
  assert.equal(late.status, 0, "a lease that runs out is waited for")
  assert.equal(late.asked.length, 3)
  assert.equal(new Set(late.asked).size, 1, "the same root is offered each time")
  assert.equal(late.waited, 2)

  const refused = sandboxRoot("ec2", 100)
  assert.equal(refused.status, 1, "an import that stays refused stops the start")
  assert.equal(refused.asked.length, 6)
  assert.equal(refused.waited, 5)
  assert.deepEqual(refused.left, [], "the key does not outlive a refused import")

  const unit = setupScript.slice(setupScript.indexOf("nessa-gateway.service <<"))
  const steps = [
    "ExecStartPre=/opt/nessa/current/nessa deployment check\n",
    "ExecStartPre=/opt/nessa/sandbox-root\n",
    "ExecStart=/opt/nessa/current/nessa server ",
  ].map((step) => unit.indexOf(step))
  assert.ok(
    steps.every((at) => at >= 0),
    JSON.stringify(steps),
  )
  assert.deepEqual(
    steps,
    [...steps].sort((a, b) => a - b),
  )
})

function switched(
  gateway: string,
  health: string,
  start = "starts",
  enterprise = "none",
) {
  const functions = [
    "runs_release",
    "serves_release",
    "enterprise_serves_release",
    "write_front",
    "switch_front",
  ].map((name) => {
    const found = setupScript.match(
      new RegExp(`^${name}\\(\\) \\{\\n[\\s\\S]*?\\n\\}(?=\\n\\n)`, "m"),
    )
    assert.ok(found, `${name} is in the boot script`)
    return found[0]
  })
  const room = mkdtempSync(join(tmpdir(), "nessa-front-"))
  const harness = `
set -euo pipefail
NESSA_VERSION=0.3.0 NESSA_ADMIN_EMAIL=a@example.com NESSA_GATEWAY_ADDRESS=gw.example.com GATEWAY_PORT=7420 NESSA_ENTERPRISE_PORT=8443
if [ "$ENTERPRISE" = none ]; then NESSA_ENTERPRISE_NAME=; else NESSA_ENTERPRISE_NAME=Acme; fi
CADDYFILE="$ROOM/Caddyfile"
polled() { wc -l < "$ROOM/polls" | tr -d " "; }
: > "$ROOM/polls"
front() {
  if grep -qs X-Nessa-Release "$CADDYFILE"; then echo written
  elif [ -s "$CADDYFILE" ]; then echo unnamed
  else echo unwritten; fi
}
systemctl() {
  case "$1" in
    show)
      if [ "$5" = nessa-enterprise.service ]; then
        echo poll >> "$ROOM/enterprise"
        if [ "$ENTERPRISE" = stopped ] && [ "$(wc -l < "$ROOM/enterprise")" -lt 4 ]; then echo 0; else echo 42; fi
      else echo poll >> "$ROOM/polls"; echo 41; fi ;;
    restart)
      echo "restart $2 front=$(front)" >> "$ROOM/log"
      if [ "$2" = nessa-gateway.service ] && [ "$START" = fails ]; then return 1; fi ;;
  esac
}
readlink() {
  if [ "$2" = /proc/42/exe ]; then
    if [ "$ENTERPRISE" = old ] && [ "$(wc -l < "$ROOM/enterprise")" -lt 4 ]; then echo /opt/nessa/0.2.2/nessa; else echo /opt/nessa/0.3.0/nessa; fi
    return
  fi
  case "$GATEWAY" in
    old) echo /opt/nessa/0.2.2/nessa ;;
    late) if [ "$(polled)" -lt 3 ]; then echo /opt/nessa/0.2.2/nessa; else echo /opt/nessa/0.3.0/nessa; fi ;;
    new) echo /opt/nessa/0.3.0/nessa ;;
  esac
}
curl() { [ "$HEALTH" = up ]; }
timeout() { echo "$4" > "$ROOM/probe"; [ "$ENTERPRISE" != deaf ] || [ "$(wc -l < "$ROOM/enterprise")" -ge 4 ]; }
sleep() { :; }
${functions.join("\n")}
trap 'echo "refused polls=$(polled)" >> "$ROOM/log"' ERR
switch_front
echo "switched polls=$(polled)" >> "$ROOM/log"
`
  try {
    const run = spawnSync("bash", ["-c", harness], {
      env: {
        PATH: process.env.PATH,
        ROOM: room,
        GATEWAY: gateway,
        HEALTH: health,
        START: start,
        ENTERPRISE: enterprise,
      },
    })
    const front = join(room, "Caddyfile")
    return {
      left: run.status,
      log: readFileSync(join(room, "log"), "utf8").trim().split("\n"),
      probe: existsSync(join(room, "probe"))
        ? readFileSync(join(room, "probe"), "utf8").trim()
        : undefined,
      front: existsSync(front) ? readFileSync(front, "utf8") : undefined,
    }
  } finally {
    rmSync(room, { recursive: true })
  }
}

test("[AWSDEP-011|test|the-health-answer-names-the-installed-release] the front names a release only once the gateway of that release answers", () => {
  const old = switched("old", "up")
  assert.deepEqual(old.log, [
    "restart nessa-gateway.service front=unwritten",
    "refused polls=120",
  ])
  assert.equal(old.front, undefined)
  assert.equal(old.left, 1)

  const silent = switched("new", "down")
  assert.deepEqual(silent.log, [
    "restart nessa-gateway.service front=unwritten",
    "refused polls=120",
  ])
  assert.equal(silent.front, undefined)

  const slow = switched("late", "up", "fails")
  assert.deepEqual(slow.log, [
    "restart nessa-gateway.service front=unwritten",
    "restart caddy.service front=written",
    "switched polls=3",
  ])
  assert.equal(slow.left, 0)

  const late = switched("late", "up")
  assert.deepEqual(late.log, [
    "restart nessa-gateway.service front=unwritten",
    "restart caddy.service front=written",
    "switched polls=3",
  ])
  assert.ok(late.front?.includes('header /health X-Nessa-Release "0.3.0"'))
  assert.ok(late.front?.includes("reverse_proxy 127.0.0.1:7420"))

  assert.ok(setupScript.includes("switch_front() {"))
  assert.ok(setupScript.endsWith("nessa-gateway.service\nswitch_front\n"))
  assert.ok(!setupScript.includes("restart caddy.service nessa-gateway.service"))
})

test("[AWSDEP-025|test|ready-waits-for-the-enterprise] the front serves people at once and names the release only when the enterprise server runs it too", () => {
  for (const held of ["stopped", "old", "deaf"]) {
    const waited = switched("new", "up", "starts", held)
    assert.deepEqual(waited.log, [
      "restart nessa-gateway.service front=unwritten",
      "restart caddy.service front=unnamed",
      "restart caddy.service front=written",
      "switched polls=1",
    ])
    assert.equal(waited.left, 0)
    assert.equal(waited.probe, ": < /dev/tcp/127.0.0.1/8443")
  }

  const running = switched("new", "up", "starts", "running")
  assert.deepEqual(running.log, [
    "restart nessa-gateway.service front=unwritten",
    "restart caddy.service front=written",
    "switched polls=1",
  ])

  const down = switched("new", "down", "starts", "running")
  assert.equal(down.front, undefined)
})

test("[AWSDEP-002|test|private-and-encrypted] the database and the blobs are private, encrypted and reached over TLS", () => {
  const database = only("AWS::RDS::DBInstance").Properties
  assert.equal(database.PubliclyAccessible, false)
  assert.equal(database.StorageEncrypted, true)
  assert.ok(
    JSON.stringify(database.MasterUserPassword).includes("resolve:secretsmanager"),
  )
  assert.equal(
    only("AWS::RDS::DBParameterGroup").Properties.Parameters["rds.force_ssl"],
    "1",
  )
  for (const [id, bucket] of ofType("AWS::S3::Bucket")) {
    assert.deepEqual(
      bucket.Properties.PublicAccessBlockConfiguration,
      {
        BlockPublicAcls: true,
        BlockPublicPolicy: true,
        IgnorePublicAcls: true,
        RestrictPublicBuckets: true,
      },
      id,
    )
    assert.equal(bucket.Properties.VersioningConfiguration.Status, "Enabled", id)
    assert.ok(bucket.Properties.BucketEncryption, id)
  }
  for (const [id, policy] of ofType("AWS::S3::BucketPolicy")) {
    const denies = policy.Properties.PolicyDocument.Statement.filter(
      (statement: any) =>
        statement.Effect === "Deny" &&
        statement.Condition?.Bool?.["aws:SecureTransport"] === "false",
    )
    assert.equal(denies.length, 1, id)
  }
  const keys = ofType("AWS::KMS::Key")
  assert.equal(keys.length, 2)
  for (const [id, key] of keys) assert.equal(key.Properties.EnableKeyRotation, true, id)
})

test("[AWSDEP-007|test|outputs] the outputs are the ones the gateway and the app read", () => {
  assert.deepEqual(Object.keys(template.Outputs).sort(), [
    "BlobBucketName",
    "BlobPrefix",
    "CellKeyArn",
    "DatabaseEndpoint",
    "DatabaseSecretArn",
    "GatewayDeployment",
    "GatewayInstanceId",
    "GatewayName",
    "GatewayPrivateAddress",
    "GatewayPublicAddress",
    "OrganizationKeyArn",
    "PrivateSubnetIds",
    "Region",
    "SandboxLaunchTemplateId",
    "SandboxLaunchTemplateVersion",
    "UserPoolClientId",
    "UserPoolDomain",
    "UserPoolId",
    "UserPoolIssuer",
  ])
})

test("[AWSDEP-001|test|body-only] the template needs no Lambda, custom resource or bootstrap", () => {
  const types = new Set(resources.map(([, resource]) => resource.Type))
  for (const type of types) {
    assert.ok(!type.startsWith("Custom::"), type)
    assert.notEqual(type, "AWS::Lambda::Function")
    assert.notEqual(type, "AWS::CloudFormation::CustomResource")
  }
  assert.deepEqual(Object.keys(template.Rules), [
    "SignInIsWhole",
    "EnterpriseHasCompanySignIn",
  ])
  assert.ok(!Object.keys(template.Parameters).includes("BootstrapVersion"))
})

test("[AWSDEP-001|test|every-resource] the stack holds exactly these resources", () => {
  const counts: Record<string, number> = {}
  for (const [, resource] of resources) {
    counts[resource.Type] = (counts[resource.Type] ?? 0) + 1
  }
  assert.deepEqual(counts, {
    "AWS::Budgets::Budget": 1,
    "AWS::CloudTrail::Trail": 1,
    "AWS::Cognito::UserPool": 1,
    "AWS::Cognito::UserPoolClient": 1,
    "AWS::Cognito::UserPoolDomain": 1,
    "AWS::Cognito::UserPoolGroup": 1,
    "AWS::Cognito::UserPoolUser": 1,
    "AWS::Cognito::UserPoolUserToGroupAttachment": 1,
    "AWS::EC2::EIP": 1,
    "AWS::EC2::EIPAssociation": 1,
    "AWS::EC2::FlowLog": 1,
    "AWS::EC2::Instance": 2,
    "AWS::EC2::InternetGateway": 1,
    "AWS::EC2::LaunchTemplate": 2,
    "AWS::EC2::Route": 4,
    "AWS::EC2::RouteTable": 4,
    "AWS::EC2::SecurityGroup": 4,
    "AWS::EC2::SecurityGroupIngress": 3,
    "AWS::EC2::Subnet": 4,
    "AWS::EC2::SubnetRouteTableAssociation": 4,
    "AWS::EC2::VPC": 1,
    "AWS::EC2::VPCEndpoint": 1,
    "AWS::EC2::VPCGatewayAttachment": 1,
    "AWS::IAM::InstanceProfile": 3,
    "AWS::IAM::Role": 4,
    "AWS::ImageBuilder::Component": 1,
    "AWS::ImageBuilder::Image": 1,
    "AWS::ImageBuilder::ImageRecipe": 1,
    "AWS::ImageBuilder::InfrastructureConfiguration": 1,
    "AWS::KMS::Key": 2,
    "AWS::RDS::DBInstance": 1,
    "AWS::RDS::DBParameterGroup": 1,
    "AWS::RDS::DBSubnetGroup": 1,
    "AWS::Route53::HostedZone": 1,
    "AWS::Route53::RecordSet": 2,
    "AWS::S3::Bucket": 2,
    "AWS::S3::BucketPolicy": 2,
    "AWS::SecretsManager::Secret": 2,
    "AWS::SecretsManager::SecretTargetAttachment": 1,
  })
})

test("[AWSDEP-002|test|closed-network] only the gateway's 80 and 443 are open to the world, its 8443 with an enterprise, and the database hears only the gateway", () => {
  const open: string[] = []
  for (const [id, group] of ofType("AWS::EC2::SecurityGroup")) {
    for (const rule of group.Properties.SecurityGroupIngress ?? []) {
      if (rule.CidrIp === "0.0.0.0/0" || rule.CidrIpv6) {
        open.push(`${id.replace(/[0-9A-F]{8}$/, "")}:${rule.FromPort}-${rule.ToPort}`)
      }
    }
  }
  assert.deepEqual(open.sort(), [
    "GatewaySecurityGroup:443-443",
    "GatewaySecurityGroup:80-80",
  ])
  const database = ofType("AWS::EC2::SecurityGroup").find(([id]) =>
    id.startsWith("DataDatabaseSecurityGroup"),
  )!
  assert.equal(database[1].Properties.SecurityGroupIngress, undefined)
  const [toWorld, within] = [true, false].map((world) =>
    ofType("AWS::EC2::SecurityGroupIngress").filter(
      ([, rule]) => (rule.Properties.CidrIp !== undefined) === world,
    ),
  )
  assert.deepEqual(
    toWorld.map(([, { Condition, Properties }]) => [
      Condition,
      Properties.GroupId["Fn::GetAtt"][0].replace(/[0-9A-F]{8}$/, ""),
      Properties.FromPort,
      Properties.ToPort,
    ]),
    [["RunsEnterprise", "GatewaySecurityGroup", ENTERPRISE_PORT, ENTERPRISE_PORT]],
  )
  const into = within.map(([, rule]) => [
    rule.Properties.GroupId["Fn::GetAtt"][0].replace(/[0-9A-F]{8}$/, ""),
    rule.Properties.SourceSecurityGroupId["Fn::GetAtt"][0].replace(/[0-9A-F]{8}$/, ""),
    rule.Properties.FromPort,
    rule.Properties.ToPort,
  ])
  assert.deepEqual(into.sort(), [
    ["DataDatabaseSecurityGroup", "GatewaySecurityGroup", 5432, 5432],
    ["GatewaySecurityGroup", "SandboxesSecurityGroup", 443, 443],
  ])
  for (const [id, subnet] of ofType("AWS::EC2::Subnet")) {
    assert.equal(subnet.Properties.MapPublicIpOnLaunch, false, id)
  }
  const database_ = only("AWS::RDS::DBInstance").Properties
  assert.equal(database_.BackupRetentionPeriod, 7)
  assert.equal(database_.DeletionProtection, true)
})

test("[AWSDEP-002|test|audited] account activity, refused traffic and blob access are logged to a bucket that is kept", () => {
  const trail = only("AWS::CloudTrail::Trail").Properties
  assert.equal(trail.IsLogging, true)
  assert.equal(trail.EnableLogFileValidation, true)
  assert.equal(trail.IsMultiRegionTrail, true)
  const flow = only("AWS::EC2::FlowLog").Properties
  assert.equal(flow.ResourceType, "VPC")
  assert.equal(flow.LogDestinationType, "s3")
  const [logsId] = ofType("AWS::S3::Bucket").find(([id]) => id.startsWith("AuditLogs"))!
  assert.deepEqual(trail.S3BucketName, { Ref: logsId })
  const [, blobs] = ofType("AWS::S3::Bucket").find(([id]) => id.startsWith("DataBlobs"))!
  assert.deepEqual(blobs.Properties.LoggingConfiguration.DestinationBucketName, {
    Ref: logsId,
  })
  assert.equal(
    blobs.Properties.BucketEncryption.ServerSideEncryptionConfiguration[0]
      .ServerSideEncryptionByDefault.SSEAlgorithm,
    "aws:kms",
  )
})

test("[AWSDEP-006|test|metadata-v2] every instance and the sandbox template take metadata service v2 only", () => {
  const templates = new Map(ofType("AWS::EC2::LaunchTemplate"))
  for (const [id, template_] of templates) {
    assert.equal(
      template_.Properties.LaunchTemplateData.MetadataOptions.HttpTokens,
      "required",
      id,
    )
  }
  for (const [id, instance] of ofType("AWS::EC2::Instance")) {
    const viaTemplate = instance.Properties.LaunchTemplate !== undefined
    assert.ok(
      viaTemplate || instance.Properties.MetadataOptions?.HttpTokens === "required",
      id,
    )
    assert.equal(instance.Properties.BlockDeviceMappings[0].Ebs.VolumeType, "gp3", id)
  }
})

test("[AWSDEP-008|test|small-by-default] the defaults are the smallest sizes that work, and nothing bills by the hour that an instance can do", () => {
  const defaults = Object.fromEntries(
    Object.entries(template.Parameters).map(([name, parameter]: [string, any]) => [
      name,
      parameter.Default,
    ]),
  )
  assert.equal(defaults.GatewayInstanceType, "t3.small")
  assert.equal(defaults.DatabaseInstanceClass, "db.t4g.micro")
  assert.equal(defaults.DatabaseMultiAz, "false")
  assert.equal(defaults.MonthlyBudgetUsd, 150)
  const [, nat] = ofType("AWS::EC2::Instance").find(([id]) => id.includes("NatInstance"))!
  assert.equal(nat.Properties.InstanceType, "t3.micro")
  const types = new Set(resources.map(([, resource]) => resource.Type))
  for (const hourly of [
    "AWS::EC2::NatGateway",
    "AWS::ElasticLoadBalancingV2::LoadBalancer",
    "AWS::Logs::LogGroup",
    "AWS::RDS::DBProxy",
  ]) {
    assert.ok(!types.has(hourly), hourly)
  }
  const endpoint = only("AWS::EC2::VPCEndpoint").Properties
  assert.equal(endpoint.VpcEndpointType, "Gateway")
  const database = only("AWS::RDS::DBInstance").Properties
  assert.equal(database.AllocatedStorage, "20")
  assert.equal(database.StorageType, "gp3")
  assert.equal(database.EnablePerformanceInsights, undefined)
  assert.equal(database.MonitoringInterval, undefined)
  const pool = only("AWS::Cognito::UserPool").Properties
  assert.equal(pool.UserPoolAddOns, undefined)
  const sandbox = ofType("AWS::EC2::LaunchTemplate").find(([id]) =>
    id.startsWith("Sandboxes"),
  )![1].Properties.LaunchTemplateData
  assert.equal(sandbox.Monitoring.Enabled, false)
  assert.equal(sandbox.InstanceInitiatedShutdownBehavior, "stop")
})

test("[AWSDEP-008|test|old-data-expires] old object versions, unfinished uploads and old logs expire, and refused traffic is the only traffic logged", () => {
  for (const [id, bucket] of ofType("AWS::S3::Bucket")) {
    const [rule] = bucket.Properties.LifecycleConfiguration.Rules
    assert.equal(rule.Status, "Enabled", id)
    assert.equal(rule.NoncurrentVersionExpiration.NoncurrentDays, 30, id)
    assert.equal(rule.AbortIncompleteMultipartUpload.DaysAfterInitiation, 2, id)
    assert.equal(rule.ExpirationInDays, id.startsWith("AuditLogs") ? 365 : undefined, id)
  }
  assert.equal(only("AWS::EC2::FlowLog").Properties.TrafficType, "REJECT")
  assert.deepEqual(only("AWS::CloudTrail::Trail").Properties.EventSelectors, [])
  const [, blobs] = ofType("AWS::S3::Bucket").find(([id]) => id.startsWith("DataBlobs"))!
  assert.equal(
    blobs.Properties.BucketEncryption.ServerSideEncryptionConfiguration[0]
      .BucketKeyEnabled,
    true,
  )
})

const IMAGE_CONDITION = "BuildsSandboxImage"
const ofImage = resources.filter(([id]) => id.startsWith("SandboxesImage"))
const imageName = {
  "Fn::Join": ["", ["nessa/sandbox@sha256:", { Ref: "SandboxArchiveSha256" }]],
}

test("[AWSIMG-001|test|built-in-the-account] the stack builds the image from the release's archive, and only for ec2 with an archive", () => {
  assert.equal(ofImage.length, 7)
  for (const [id, resource] of ofImage)
    assert.equal(resource.Condition, IMAGE_CONDITION, id)
  assert.deepEqual(template.Conditions[IMAGE_CONDITION], {
    "Fn::And": [
      { "Fn::Equals": [{ Ref: "SandboxProvider" }, "ec2"] },
      { "Fn::Not": [{ "Fn::Equals": [{ Ref: "SandboxArchiveUrl" }, ""] }] },
    ],
  })
  const [text, values] = only("AWS::ImageBuilder::Component").Properties.Data["Fn::Sub"]
  assert.deepEqual(values, {
    Url: { Ref: "SandboxArchiveUrl" },
    Sha256: { Ref: "SandboxArchiveSha256" },
  })
  const steps = ["curl ", "sha256sum -c", "tar -xzf", "install-aws.sh"].map((step) =>
    text.indexOf(step),
  )
  assert.ok(steps.every((at) => at > 0))
  assert.deepEqual(
    steps,
    [...steps].sort((a, b) => a - b),
  )
})

test("[AWSIMG-002|test|named-by-its-archive] the image and the gateway carry one name, made from the archive's sha256", () => {
  const recipe = only("AWS::ImageBuilder::ImageRecipe").Properties
  assert.deepEqual(recipe.AmiTags, {
    Name: "nessa-sandbox",
    nessa_deployment: { Ref: "DeploymentId" },
    nessa_image: imageName,
  })
  const gateway = JSON.stringify(gatewayInstance().Properties.UserData)
  assert.ok(
    gateway.includes(
      JSON.stringify({ "Fn::If": [IMAGE_CONDITION, imageName, { Ref: "SandboxImage" }] }),
    ),
  )
})

test("[AWSIMG-003|test|a-new-archive-builds-beside-the-old-image] another archive or another way to build is another recipe", () => {
  const name = (type: string) => only(type).Properties.Name["Fn::Join"][1]
  for (const type of ["AWS::ImageBuilder::Component", "AWS::ImageBuilder::ImageRecipe"]) {
    const [made, stack, archive] = name(type)
    assert.match(made, /^nessa-sandbox-[0-9a-f]{8}$/)
    assert.match(JSON.stringify(stack), /AWS::StackId/)
    assert.deepEqual(archive, { Ref: "SandboxArchiveSha256" })
  }
})

test("[AWSIMG-004|test|gateway-waits-for-the-image] the gateway starts or changes only once the image is there", () => {
  const gateway = gatewayInstance()
  assert.deepEqual(gateway.Metadata.SandboxImage, {
    "Fn::If": [
      IMAGE_CONDITION,
      { Ref: ofImage.find(([, { Type }]) => Type === "AWS::ImageBuilder::Image")![0] },
      { Ref: "AWS::NoValue" },
    ],
  })
})

test("[AWSIMG-005|test|nothing-left-of-a-build] the build machine is small, closed and ended, and an image goes with the stack or its successor", () => {
  const machine = only("AWS::ImageBuilder::InfrastructureConfiguration").Properties
  assert.deepEqual(machine.InstanceTypes, ["t4g.small"])
  assert.equal(machine.TerminateInstanceOnFailure, true)
  assert.equal(machine.InstanceMetadataOptions.HttpTokens, "required")
  assert.equal(machine.KeyPair, undefined)
  assert.equal(machine.SecurityGroupIds.length, 1)
  assert.ok(
    machine.SecurityGroupIds[0]["Fn::GetAtt"][0].startsWith("SandboxesSecurityGroup"),
  )
  const image = only("AWS::ImageBuilder::Image")
  assert.equal(image.DeletionPolicy, undefined)
  assert.ok(image.Properties.DeletionSettings.ExecutionRole)
  assert.ok(
    image.DependsOn.some((id: string) => id.includes("PrivateSubnet1DefaultRoute")),
  )
  assert.equal(
    only("AWS::ImageBuilder::ImageRecipe").Properties.BlockDeviceMappings[0].Ebs
      .Encrypted,
    true,
  )
})
