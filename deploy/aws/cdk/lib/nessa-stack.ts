import {
  Aws,
  aws_ec2 as ec2,
  type CfnElement,
  CfnOutput,
  Fn,
  Stack,
  type StackProps,
  Tags,
} from "aws-cdk-lib"
import type { Construct } from "constructs"
import { Audit } from "./audit.ts"
import { Data } from "./data.ts"
import { Enterprise } from "./enterprise.ts"
import { Gateway } from "./gateway.ts"
import { gatewayStatements, peopleStatement } from "./gateway-policy.ts"
import { Network } from "./network.ts"
import { declareParameters } from "./parameters.ts"
import { Sandboxes } from "./sandboxes.ts"
import { SignIn } from "./sign-in.ts"

export const TEMPLATE_DESCRIPTION =
  "Nessa team gateway: everything Nessa runs in this account, in one stack."

export class NessaStack extends Stack {
  constructor(scope: Construct, id: string, props?: StackProps) {
    super(scope, id, {
      description: TEMPLATE_DESCRIPTION,
      terminationProtection: true,
      ...props,
    })

    const parameters = declareParameters(this)

    const audit = new Audit(this, "Audit", {
      adminEmail: parameters.adminEmail,
      monthlyBudgetUsd: parameters.monthlyBudgetUsd,
      hasBudget: parameters.hasBudget,
    })
    const network = new Network(this, "Network", {
      hostImageId: parameters.hostImageId,
      flowLogs: audit.logs,
    })
    const sandboxes = new Sandboxes(this, "Sandboxes", {
      vpc: network.vpc,
      cidr: network.cidr,
      deploymentId: parameters.deploymentId,
      archiveUrl: parameters.sandboxArchiveUrl,
      archiveSha256: parameters.sandboxArchiveSha256,
      builtHere: parameters.buildsSandboxImage,
    })
    const data = new Data(this, "Data", {
      vpc: network.vpc,
      accessLogs: audit.logs,
      databaseInstanceClass: parameters.databaseInstanceClass,
      isMultiAz: parameters.isMultiAz,
    })
    const signIn = new SignIn(this, "SignIn", {
      gatewayAddress: parameters.gatewayAddress,
      adminEmail: parameters.adminEmail,
      made: parameters.makesSignIn,
    })
    const signedInBy = (made: string, company: string) =>
      Fn.conditionIf(parameters.makesSignIn.logicalId, made, company).toString()

    const sandboxSubnets = network.vpc.privateSubnets.map((subnet) => subnet.subnetId)
    const databaseEndpoint = Fn.join(":", [
      data.database.dbInstanceEndpointAddress,
      data.database.dbInstanceEndpointPort,
    ])
    const enterprise = new Enterprise(this, "Enterprise", parameters.runsEnterprise)
    const gateway = new Gateway(this, "Gateway", {
      vpc: network.vpc,
      hostImageId: parameters.hostImageId,
      instanceType: parameters.gatewayInstanceType,
      gatewayAddress: parameters.gatewayAddress,
      hostedZoneId: parameters.hostedZoneId,
      hasHostedZone: parameters.hasHostedZone,
      statements: gatewayStatements({
        stack: this,
        deploymentId: parameters.deploymentId,
        sandboxInstanceTypes: parameters.sandboxInstanceTypes,
        sandboxLaunchTemplateId: sandboxes.launchTemplate.ref,
        sandboxSecurityGroupId: sandboxes.securityGroup.securityGroupId,
        sandboxSubnetIds: sandboxSubnets,
        blobBucketArn: data.blobs.bucketArn,
        cellKeyArn: data.cellKey.keyArn,
        organizationKeyArn: data.organizationKey.keyArn,
        databaseSecretArn: data.databaseSecretArn,
      }),
      people: peopleStatement(signIn.pool.userPoolArn),
      makesSignIn: parameters.makesSignIn,
      enterprise,
      blobBucketLogicalId: this.getLogicalId(data.blobs.node.defaultChild as CfnElement),
      environment: Gateway.environment({
        region: this.region,
        deploymentId: parameters.deploymentId,
        cellId: parameters.cellId,
        gatewayAddress: parameters.gatewayAddress,
        adminEmail: parameters.adminEmail,
        nessaVersion: parameters.nessaVersion,
        bundleUrl: parameters.bundleUrl,
        bundleSha256: parameters.bundleSha256,
        provider: signedInBy("cognito", "oidc"),
        issuer: signedInBy(signIn.issuer, parameters.identityIssuer),
        clientId: signedInBy(signIn.client.userPoolClientId, parameters.identityClientId),
        enterpriseName: parameters.enterpriseName,
        enterpriseIdentitySecretArn: enterprise.identitySecretArn,
        userPoolId: signedInBy(signIn.pool.userPoolId, ""),
        cellKeyArn: data.cellKey.keyArn,
        organizationKeyArn: data.organizationKey.keyArn,
        blobBucket: data.blobs.bucketName,
        databaseEndpoint,
        databaseSecretArn: data.databaseSecretArn,
        sandboxLaunchTemplate: sandboxes.launchTemplate.ref,
        sandboxLaunchTemplateVersion: sandboxes.launchTemplate.attrLatestVersionNumber,
        sandboxSubnets,
        sandboxInstanceTypes: parameters.sandboxInstanceTypes,
        sandboxImage: Fn.conditionIf(
          parameters.buildsSandboxImage.logicalId,
          sandboxes.built.name,
          parameters.givenImage,
        ).toString(),
        sandboxProvider: parameters.sandboxProvider,
      }),
    })

    gateway.instance.instance.addMetadata(
      "SandboxImage",
      Fn.conditionIf(
        parameters.buildsSandboxImage.logicalId,
        sandboxes.built.image.ref,
        Aws.NO_VALUE,
      ),
    )
    for (const tag of ["aws-cdk:subnet-name", "aws-cdk:subnet-type"]) {
      Tags.of(this).remove(tag)
    }

    gateway.securityGroup.addIngressRule(
      sandboxes.securityGroup,
      ec2.Port.tcp(443),
      "Sandbox runners dial the leader and the model egress",
    )
    data.databaseSecurityGroup.addIngressRule(
      gateway.securityGroup,
      ec2.Port.tcp(5432),
      "The gateway",
    )

    const outputs: Record<string, [string, string]> = {
      GatewayDeployment: [parameters.deploymentId, "The deployment id."],
      GatewayName: [parameters.gatewayAddress, "The name people reach the gateway at."],
      GatewayPublicAddress: [
        gateway.publicAddress,
        "Point the gateway's DNS record here.",
      ],
      GatewayPrivateAddress: [
        gateway.instance.instancePrivateIp,
        "What sandbox runners dial.",
      ],
      GatewayInstanceId: [gateway.instance.instanceId, "The gateway instance."],
      Region: [this.region, "Ec2Config.region"],
      SandboxLaunchTemplateId: [
        sandboxes.launchTemplate.ref,
        "Ec2Config.launch_template",
      ],
      SandboxLaunchTemplateVersion: [
        sandboxes.launchTemplate.attrLatestVersionNumber,
        "Ec2Config.launch_template_version",
      ],
      PrivateSubnetIds: [Fn.join(",", sandboxSubnets), "Ec2Config.subnets"],
      BlobBucketName: [data.blobs.bucketName, "The blob store of the cell."],
      BlobPrefix: [
        Fn.join("", ["d_", parameters.deploymentId, "/"]),
        "The gateway's prefix in it.",
      ],
      CellKeyArn: [data.cellKey.keyArn, "The KMS key of the cell."],
      OrganizationKeyArn: [
        data.organizationKey.keyArn,
        "The KMS key of the organization's deployment.",
      ],
      DatabaseEndpoint: [databaseEndpoint, "Postgres, host and port."],
      DatabaseSecretArn: [data.databaseSecretArn, "The database password AWS manages."],
    }
    for (const [name, [value, description]] of Object.entries(outputs)) {
      new CfnOutput(this, name, { value, description })
    }
    const ofSignIn: Record<string, [string, string]> = {
      UserPoolId: [signIn.pool.userPoolId, "The sign-in pool."],
      UserPoolClientId: [
        signIn.client.userPoolClientId,
        "The client Nessa apps sign in with.",
      ],
      UserPoolIssuer: [signIn.issuer, "The issuer of the pool's tokens."],
      UserPoolDomain: [signIn.hostedDomain, "Where people sign in."],
    }
    for (const [name, [value, description]] of Object.entries(ofSignIn)) {
      new CfnOutput(this, name, { value, description, condition: parameters.makesSignIn })
    }
  }
}
