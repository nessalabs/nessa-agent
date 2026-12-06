import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import { nessaApp } from "../lib/app.ts"
import { SANDBOX_KEY_TAG, STACK_NAME, TEMPLATE_BODY_LIMIT_BYTES } from "../lib/names.ts"
import { synthesize, TEMPLATE_PATH } from "../lib/template.ts"

const { template, pretty, bodyBytes } = synthesize()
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
const statements = () =>
  gatewayRole().Properties.Policies[0].PolicyDocument.Statement as any[]

test("[AWSDEP-001|test|committed-template-current] the committed template is what the app synthesizes", () => {
  assert.equal(readFileSync(TEMPLATE_PATH, "utf8"), pretty)
})

test("[AWSDEP-001|test|fits-one-request] the template fits in one CloudFormation request", () => {
  assert.ok(bodyBytes <= TEMPLATE_BODY_LIMIT_BYTES, `${bodyBytes} bytes`)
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
    statements().map((statement) => [statement.Sid, [statement.Action].flat()]),
    [
      ["ReadInstancesAndImages", ["ec2:DescribeInstances", "ec2:DescribeImages"]],
      ["LaunchTaggedSandboxesFromTheTemplate", ["ec2:RunInstances"]],
      ["LaunchTaggedSandboxDisks", ["ec2:RunInstances"]],
      ["LaunchOnlyWithTheSandboxNetwork", ["ec2:RunInstances"]],
      ["LaunchOnlyThisDeploymentsImages", ["ec2:RunInstances"]],
      ["TagOnlyWhatALaunchMakes", ["ec2:CreateTags"]],
      [
        "ChangeOnlyThisDeploymentsSandboxes",
        ["ec2:StartInstances", "ec2:StopInstances", "ec2:TerminateInstances"],
      ],
      [
        "ReadAndWriteThisDeploymentsBlobs",
        ["s3:GetObject", "s3:PutObject", "s3:DeleteObject"],
      ],
      ["ListThisDeploymentsBlobs", ["s3:ListBucket"]],
      [
        "UseTheCellKey",
        ["kms:Encrypt", "kms:Decrypt", "kms:GenerateDataKey", "kms:DescribeKey"],
      ],
      ["ReadTheDatabasePassword", ["secretsmanager:GetSecretValue"]],
      [
        "InviteAndRemovePeople",
        [
          "cognito-idp:AdminCreateUser",
          "cognito-idp:AdminDeleteUser",
          "cognito-idp:AdminDisableUser",
          "cognito-idp:AdminEnableUser",
          "cognito-idp:AdminGetUser",
          "cognito-idp:AdminUpdateUserAttributes",
          "cognito-idp:AdminUserGlobalSignOut",
          "cognito-idp:AdminAddUserToGroup",
          "cognito-idp:AdminRemoveUserFromGroup",
          "cognito-idp:ListUsers",
          "cognito-idp:ListUsersInGroup",
        ],
      ],
    ],
  )
  assert.deepEqual(gatewayRole().Properties.ManagedPolicyArns.length, 1)
})

test("[AWSDEP-003|test|no-wildcard-actions] no statement allows an action by wildcard, and only the two reads take every resource", () => {
  for (const statement of statements()) {
    assert.equal(statement.Effect, "Allow")
    for (const action of [statement.Action].flat()) {
      assert.ok(!action.includes("*"), action)
      assert.notEqual(action, "iam:PassRole")
    }
    if ([statement.Resource].flat().includes("*")) {
      assert.equal(statement.Sid, "ReadInstancesAndImages")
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
  assert.equal(client.ExplicitAuthFlows, undefined)
  assert.deepEqual(client.SupportedIdentityProviders, ["COGNITO"])
  assert.equal(client.CallbackURLs[0], "http://127.0.0.1/callback")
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
    assert.equal(instance.Properties.DisableApiTermination, true, id)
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
  assert.ok(literal.length < 12_000, `${literal.length} bytes before values`)
  assert.ok(literal.includes("[scripts-user, always]"))
  assert.ok(literal.includes("sha256sum --check"))
})

test("[AWSDEP-002|test|private-and-encrypted] the database and the blobs are private, encrypted and reached over TLS", () => {
  const database = only("AWS::RDS::DBInstance").Properties
  assert.equal(database.PubliclyAccessible, false)
  assert.equal(database.StorageEncrypted, true)
  assert.equal(database.ManageMasterUserPassword, true)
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
  assert.equal(only("AWS::KMS::Key").Properties.EnableKeyRotation, true)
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
    "GatewayRoleArn",
    "GatewayVersion",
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
  assert.equal(template.Rules, undefined)
  assert.ok(!Object.keys(template.Parameters).includes("BootstrapVersion"))
})
