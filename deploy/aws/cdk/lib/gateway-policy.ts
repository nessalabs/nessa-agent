import { aws_iam as iam, Stack } from "aws-cdk-lib"
import { DEPLOYMENT_TAG, SANDBOX_KEY_PATTERN, SANDBOX_KEY_TAG } from "./names.ts"

export interface GatewayPolicyProps {
  readonly stack: Stack
  readonly deploymentId: string
  readonly sandboxInstanceTypes: string[]
  readonly sandboxLaunchTemplateId: string
  readonly sandboxSecurityGroupId: string
  readonly sandboxSubnetIds: string[]
  readonly blobBucketArn: string
  readonly cellKeyArn: string
  readonly organizationKeyArn: string
  readonly databaseSecretArn: string
}

export function gatewayStatements(props: GatewayPolicyProps): iam.PolicyStatement[] {
  const { stack } = props
  const ec2 = (resource: string) =>
    stack.formatArn({ service: "ec2", resource, resourceName: "*" })
  const ec2Named = (resource: string, name: string) =>
    stack.formatArn({ service: "ec2", resource, resourceName: name })
  const ec2Shared = (resource: string) =>
    stack.formatArn({ service: "ec2", account: "", resource, resourceName: "*" })
  const launchTemplate = ec2Named("launch-template", props.sandboxLaunchTemplateId)
  const ownDeployment = { [`aws:RequestTag/${DEPLOYMENT_TAG}`]: props.deploymentId }
  const blobPrefix = `d_${props.deploymentId}/*`

  return [
    new iam.PolicyStatement({
      sid: "ReadInstancesAndImages",
      actions: ["ec2:DescribeInstances", "ec2:DescribeImages"],
      resources: ["*"],
    }),
    new iam.PolicyStatement({
      sid: "LaunchTaggedSandboxesFromTheTemplate",
      actions: ["ec2:RunInstances"],
      resources: [ec2("instance")],
      conditions: {
        StringEquals: {
          ...ownDeployment,
          "ec2:InstanceType": props.sandboxInstanceTypes,
        },
        ArnEquals: { "ec2:LaunchTemplate": launchTemplate },
      },
    }),
    new iam.PolicyStatement({
      sid: "LaunchTaggedSandboxDisks",
      actions: ["ec2:RunInstances"],
      resources: [ec2("volume")],
      conditions: { StringEquals: ownDeployment },
    }),
    new iam.PolicyStatement({
      sid: "LaunchOnlyWithTheSandboxNetwork",
      actions: ["ec2:RunInstances"],
      resources: [
        ec2("network-interface"),
        ec2Shared("snapshot"),
        ec2Named("security-group", props.sandboxSecurityGroupId),
        launchTemplate,
        ...props.sandboxSubnetIds.map((id) => ec2Named("subnet", id)),
      ],
    }),
    new iam.PolicyStatement({
      sid: "LaunchOnlyThisDeploymentsImages",
      actions: ["ec2:RunInstances"],
      resources: [ec2Shared("image")],
      conditions: {
        StringEquals: { [`ec2:ResourceTag/${DEPLOYMENT_TAG}`]: props.deploymentId },
      },
    }),
    new iam.PolicyStatement({
      sid: "TagOnlyWhatALaunchMakes",
      actions: ["ec2:CreateTags"],
      resources: [ec2("instance"), ec2("volume")],
      conditions: { StringEquals: { "ec2:CreateAction": "RunInstances" } },
    }),
    new iam.PolicyStatement({
      sid: "ChangeOnlyThisDeploymentsSandboxes",
      actions: ["ec2:StartInstances", "ec2:StopInstances", "ec2:TerminateInstances"],
      resources: [ec2("instance")],
      conditions: {
        StringEquals: { [`ec2:ResourceTag/${DEPLOYMENT_TAG}`]: props.deploymentId },
        StringLike: { [`ec2:ResourceTag/${SANDBOX_KEY_TAG}`]: SANDBOX_KEY_PATTERN },
      },
    }),
    new iam.PolicyStatement({
      sid: "ReadAndWriteThisDeploymentsBlobs",
      actions: [
        "s3:GetObject",
        "s3:PutObject",
        "s3:DeleteObject",
        "s3:AbortMultipartUpload",
      ],
      resources: [`${props.blobBucketArn}/${blobPrefix}`],
    }),
    new iam.PolicyStatement({
      sid: "ListThisDeploymentsBlobs",
      actions: ["s3:ListBucket"],
      resources: [props.blobBucketArn],
      conditions: { StringLike: { "s3:prefix": blobPrefix } },
    }),
    new iam.PolicyStatement({
      sid: "UseTheCellKey",
      actions: ["kms:Encrypt", "kms:Decrypt", "kms:GenerateDataKey", "kms:DescribeKey"],
      resources: [props.cellKeyArn],
    }),
    new iam.PolicyStatement({
      sid: "UseTheOrganizationKey",
      actions: ["kms:Encrypt", "kms:Decrypt", "kms:DescribeKey"],
      resources: [props.organizationKeyArn],
    }),
    new iam.PolicyStatement({
      sid: "ReadTheDatabasePassword",
      actions: ["secretsmanager:GetSecretValue"],
      resources: [props.databaseSecretArn],
    }),
    new iam.PolicyStatement({
      sid: "LetAnAdminOpenASession",
      actions: [
        "ssm:UpdateInstanceInformation",
        "ssmmessages:CreateControlChannel",
        "ssmmessages:CreateDataChannel",
        "ssmmessages:OpenControlChannel",
        "ssmmessages:OpenDataChannel",
      ],
      resources: ["*"],
    }),
  ]
}

export function peopleStatement(userPoolArn: string): iam.PolicyStatement {
  return new iam.PolicyStatement({
    sid: "InviteAndRemovePeople",
    actions: [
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
    resources: [userPoolArn],
  })
}
