import { readFileSync } from "node:fs"
import {
  Aws,
  aws_ec2 as ec2,
  aws_iam as iam,
  aws_route53 as route53,
  type CfnCondition,
  Fn,
  Stack,
  Validations,
} from "aws-cdk-lib"
import { Construct } from "constructs"
import { hostImage } from "./host-image.ts"
import { ADMIN_GROUP, ENTERPRISE_PORT } from "./names.ts"

const BOOT_SCRIPT = readFileSync(
  new URL("./boot/gateway-boot.sh", import.meta.url),
  "utf8",
)

const RUN_ON_EVERY_BOOT = [
  "#cloud-config",
  "cloud_final_modules:",
  "  - [scripts-user, always]",
  "",
].join("\n")

export interface GatewayProps {
  readonly vpc: ec2.IVpc
  readonly hostImageId: string
  readonly instanceType: string
  readonly gatewayAddress: string
  readonly hostedZoneId: string
  readonly hasHostedZone: CfnCondition
  readonly statements: iam.PolicyStatement[]
  readonly people: iam.PolicyStatement
  readonly makesSignIn: CfnCondition
  readonly runsEnterprise: CfnCondition
  readonly blobBucketLogicalId: string
  readonly environment: Record<string, string>
}

export class Gateway extends Construct {
  readonly securityGroup: ec2.SecurityGroup
  readonly role: iam.Role
  readonly instance: ec2.Instance
  readonly publicAddress: string

  constructor(scope: Construct, id: string, props: GatewayProps) {
    super(scope, id)

    this.securityGroup = new ec2.SecurityGroup(this, "SecurityGroup", {
      vpc: props.vpc,
      description:
        "The team gateway: the public reaches it on 80 and 443, sandboxes on 443.",
      allowAllOutbound: true,
    })
    this.securityGroup.addIngressRule(
      ec2.Peer.anyIpv4(),
      ec2.Port.tcp(443),
      "The public origin",
    )
    this.securityGroup.addIngressRule(
      ec2.Peer.anyIpv4(),
      ec2.Port.tcp(80),
      "The certificate authority and redirects to 443",
    )
    const enterprise = new ec2.CfnSecurityGroupIngress(this, "EnterpriseIngress", {
      groupId: this.securityGroup.securityGroupId,
      ipProtocol: "tcp",
      fromPort: ENTERPRISE_PORT,
      toPort: ENTERPRISE_PORT,
      cidrIp: "0.0.0.0/0",
      description: "The enterprise's other organizations",
    })
    enterprise.cfnOptions.condition = props.runsEnterprise

    this.role = new iam.Role(this, "Role", {
      assumedBy: new iam.ServicePrincipal("ec2.amazonaws.com"),
      description: "What the Nessa gateway instance may do. Sandboxes get no role.",
      inlinePolicies: {
        gateway: new iam.PolicyDocument({ statements: props.statements }),
      },
    })

    const madeRole = this.role.node.defaultChild as iam.CfnRole
    madeRole.addPropertyOverride(
      "Policies.1",
      Fn.conditionIf(
        props.makesSignIn.logicalId,
        {
          PolicyName: "people",
          PolicyDocument: new iam.PolicyDocument({ statements: [props.people] }),
        },
        Aws.NO_VALUE,
      ),
    )

    const environment = Object.entries(props.environment).map(
      ([name, value]) => `${name}='${value}'`,
    )
    const script = ec2.UserData.custom(
      [
        "#!/bin/bash",
        "install -d -m 0755 /etc/nessa",
        "cat > /etc/nessa/stack.env <<'STACK'",
        ...environment,
        "STACK",
        BOOT_SCRIPT,
      ].join("\n"),
    )
    const userData = new ec2.MultipartUserData()
    userData.addPart(
      ec2.MultipartBody.fromRawBody({
        contentType: "text/cloud-config",
        body: RUN_ON_EVERY_BOOT,
      }),
    )
    userData.addPart(
      ec2.MultipartBody.fromUserData(script, 'text/x-shellscript; charset="utf-8"'),
    )

    this.instance = new ec2.Instance(this, "Instance", {
      vpc: props.vpc,
      vpcSubnets: {
        subnetType: ec2.SubnetType.PUBLIC,
        availabilityZones: [props.vpc.availabilityZones[0]],
      },
      instanceType: new ec2.InstanceType(props.instanceType),
      machineImage: hostImage(props.hostImageId),
      securityGroup: this.securityGroup,
      role: this.role,
      userData,
      userDataCausesReplacement: false,
      requireImdsv2: true,
      detailedMonitoring: false,
      blockDevices: [
        {
          deviceName: "/dev/xvda",
          volume: ec2.BlockDeviceVolume.ebs(20, {
            volumeType: ec2.EbsDeviceVolumeType.GP3,
            encrypted: true,
          }),
        },
      ],
    })

    Validations.of(this.securityGroup).acknowledge({
      id: "AwsSolutions-EC23",
      reason:
        "The gateway is the public origin people and phones sign in to. Only 80 and 443 are open.",
    })
    Validations.of(enterprise).acknowledge({
      id: "AwsSolutions-EC23",
      reason:
        "The gateways of the other organizations reach the enterprise server from anywhere. It lets in only an organization it holds, or one with an invite.",
    })
    Validations.of(this.instance).acknowledge({
      id: "AwsSolutions-EC28",
      reason:
        "The gateway reports its own health. One-minute EC2 metrics are a cost the admin can add.",
    })
    Validations.of(this.instance).acknowledge({
      id: "AwsSolutions-EC29",
      reason:
        "The stack has termination protection. On the instance it would stop CloudFormation rolling back or replacing it.",
    })
    const role = Validations.of(this.role)
    const wildcards: Record<string, string> = {
      "Resource::*":
        "ec2:DescribeInstances, ec2:DescribeImages and the Session Manager channel actions take no resource.",
      "Resource::arn:<AWS::Partition>:ec2:<AWS::Region>:<AWS::AccountId>:instance/*":
        "A sandbox instance has no id before it is launched. The statements are held to this deployment by tag, launch template and instance type.",
      "Resource::arn:<AWS::Partition>:ec2:<AWS::Region>:<AWS::AccountId>:volume/*":
        "A sandbox disk has no id before it is launched. The statement requires this deployment's tag.",
      "Resource::arn:<AWS::Partition>:ec2:<AWS::Region>:<AWS::AccountId>:network-interface/*":
        "RunInstances makes the interface. It can only sit in the sandbox subnets and security group named beside it.",
      "Resource::arn:<AWS::Partition>:ec2:<AWS::Region>::snapshot/*":
        "RunInstances reads the snapshot behind whichever sandbox image is launched.",
      "Resource::arn:<AWS::Partition>:ec2:<AWS::Region>::image/*":
        "The statement requires this deployment's tag on the image.",
      [`Resource::<${props.blobBucketLogicalId}.Arn>/d_<DeploymentId>/*`]:
        "The gateway reads and writes every blob under its own deployment prefix and nothing outside it.",
    }
    for (const [finding, reason] of Object.entries(wildcards)) {
      role.acknowledge({ id: `AwsSolutions-IAM5[${finding}]`, reason })
    }

    const address = new ec2.CfnEIP(this, "Address", { domain: "vpc" })
    address.node.addDependency(props.vpc.internetConnectivityEstablished)
    new ec2.CfnEIPAssociation(this, "AddressOfInstance", {
      allocationId: address.attrAllocationId,
      instanceId: this.instance.instanceId,
    })
    this.publicAddress = address.attrPublicIp

    const record = new route53.CfnRecordSet(this, "PublicName", {
      hostedZoneId: props.hostedZoneId,
      name: props.gatewayAddress,
      type: "A",
      ttl: "300",
      resourceRecords: [address.attrPublicIp],
    })
    record.cfnOptions.condition = props.hasHostedZone

    const inside = new route53.CfnHostedZone(this, "NameInsideTheNetwork", {
      name: props.gatewayAddress,
      vpcs: [{ vpcId: props.vpc.vpcId, vpcRegion: Stack.of(this).region }],
      hostedZoneConfig: {
        comment: "Sandboxes reach the gateway at its private address.",
      },
    })
    new route53.CfnRecordSet(this, "PrivateName", {
      hostedZoneId: inside.attrId,
      name: props.gatewayAddress,
      type: "A",
      ttl: "60",
      resourceRecords: [this.instance.instancePrivateIp],
    })
  }

  static environment(values: {
    region: string
    deploymentId: string
    cellId: string
    gatewayAddress: string
    adminEmail: string
    nessaVersion: string
    bundleUrl: string
    bundleSha256: string
    provider: string
    issuer: string
    clientId: string
    enterpriseName: string
    userPoolId: string
    cellKeyArn: string
    organizationKeyArn: string
    blobBucket: string
    databaseEndpoint: string
    databaseSecretArn: string
    sandboxLaunchTemplate: string
    sandboxLaunchTemplateVersion: string
    sandboxSubnets: string[]
    sandboxInstanceTypes: string[]
    sandboxImage: string
    sandboxProvider: string
  }): Record<string, string> {
    return {
      NESSA_AWS_REGION: values.region,
      NESSA_DEPLOYMENT_ID: values.deploymentId,
      NESSA_CELL_ID: values.cellId,
      NESSA_GATEWAY_ADDRESS: values.gatewayAddress,
      NESSA_ADMIN_EMAIL: values.adminEmail,
      NESSA_VERSION: values.nessaVersion,
      NESSA_BUNDLE_URL: values.bundleUrl,
      NESSA_BUNDLE_SHA256: values.bundleSha256,
      NESSA_IDENTITY_PROVIDER: values.provider,
      NESSA_IDENTITY_ISSUER: values.issuer,
      NESSA_IDENTITY_CLIENT_ID: values.clientId,
      NESSA_ENTERPRISE_NAME: values.enterpriseName,
      NESSA_ENTERPRISE_PORT: String(ENTERPRISE_PORT),
      NESSA_IDENTITY_USER_POOL_ID: values.userPoolId,
      NESSA_IDENTITY_ADMIN_ROLE: ADMIN_GROUP,
      NESSA_CELL_KEY_ARN: values.cellKeyArn,
      NESSA_ORGANIZATION_KEY_ARN: values.organizationKeyArn,
      NESSA_BLOB_BUCKET: values.blobBucket,
      NESSA_DATABASE_ENDPOINT: values.databaseEndpoint,
      NESSA_DATABASE_SECRET_ARN: values.databaseSecretArn,
      NESSA_SANDBOX_LAUNCH_TEMPLATE: values.sandboxLaunchTemplate,
      NESSA_SANDBOX_LAUNCH_TEMPLATE_VERSION: values.sandboxLaunchTemplateVersion,
      NESSA_SANDBOX_SUBNETS: Fn.join(",", values.sandboxSubnets),
      NESSA_SANDBOX_INSTANCE_TYPES: Fn.join(",", values.sandboxInstanceTypes),
      NESSA_SANDBOX_IMAGE: values.sandboxImage,
      NESSA_SANDBOX_COMPUTE: values.sandboxProvider,
    }
  }
}
