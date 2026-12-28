import { createHash } from "node:crypto"
import {
  Aws,
  aws_ec2 as ec2,
  aws_iam as iam,
  aws_imagebuilder as imagebuilder,
  type CfnCondition,
  type CfnResource,
  Fn,
  Validations,
} from "aws-cdk-lib"
import { Construct } from "constructs"
import { DEPLOYMENT_TAG, SANDBOX_IMAGE_TAG } from "./names.ts"

const PARENT_IMAGE =
  "ssm:/aws/service/canonical/ubuntu/server/24.04/stable/current/arm64/hvm/ebs-gp3/ami-id"

const INSTALL = `name: nessa-sandbox
schemaVersion: 1.0
phases:
- name: build
  steps:
  - name: install
    action: ExecuteBash
    inputs:
      commands:
      - |
        set -eu
        cd "$(mktemp -d)"
        curl -fsSL --retry 5 -o image.tar.gz '\${Url}'
        echo '\${Sha256}  image.tar.gz' | sha256sum -c
        tar -xzf image.tar.gz ./install
        sh install/install-aws.sh "$PWD/image.tar.gz"
`

export interface SandboxImageProps {
  readonly vpc: ec2.IVpc
  readonly securityGroup: ec2.ISecurityGroup
  readonly deploymentId: string
  readonly archiveUrl: string
  readonly archiveSha256: string
  readonly builtHere: CfnCondition
}

export class SandboxImage extends Construct {
  readonly name: string
  readonly image: imagebuilder.CfnImage

  constructor(scope: Construct, id: string, props: SandboxImageProps) {
    super(scope, id)

    this.name = Fn.join("", ["nessa/sandbox@sha256:", props.archiveSha256])

    const buildRole = new iam.Role(this, "BuildRole", {
      assumedBy: new iam.ServicePrincipal("ec2.amazonaws.com"),
      managedPolicies: [
        iam.ManagedPolicy.fromAwsManagedPolicyName("EC2InstanceProfileForImageBuilder"),
        iam.ManagedPolicy.fromAwsManagedPolicyName("AmazonSSMManagedInstanceCore"),
      ],
    })
    const cleanupRole = new iam.Role(this, "CleanupRole", {
      assumedBy: new iam.ServicePrincipal("imagebuilder.amazonaws.com"),
      managedPolicies: [
        iam.ManagedPolicy.fromAwsManagedPolicyName(
          "service-role/EC2ImageBuilderLifecycleExecutionPolicy",
        ),
      ],
    })
    const profile = new iam.CfnInstanceProfile(this, "BuildProfile", {
      roles: [buildRole.roleName],
    })

    const blockDeviceMappings = [
      {
        deviceName: "/dev/sda1",
        ebs: {
          encrypted: true,
          volumeType: "gp3",
          volumeSize: 8,
          deleteOnTermination: true,
        },
      },
    ]
    const amiTags = {
      Name: "nessa-sandbox",
      [DEPLOYMENT_TAG]: props.deploymentId,
      [SANDBOX_IMAGE_TAG]: this.name,
    }
    const recipeOf = createHash("sha256").update(
      JSON.stringify([PARENT_IMAGE, INSTALL, blockDeviceMappings, Object.keys(amiTags)]),
    )
    const stackOf = Fn.select(0, Fn.split("-", Fn.select(2, Fn.split("/", Aws.STACK_ID))))
    const name = Fn.join("-", [
      "nessa-sandbox",
      recipeOf.digest("hex").slice(0, 8),
      stackOf,
      props.archiveSha256,
    ])
    const component = new imagebuilder.CfnComponent(this, "Component", {
      name,
      version: "1.0.0",
      platform: "Linux",
      data: Fn.sub(INSTALL, { Url: props.archiveUrl, Sha256: props.archiveSha256 }),
    })
    const recipe = new imagebuilder.CfnImageRecipe(this, "Recipe", {
      name,
      version: "1.0.0",
      parentImage: PARENT_IMAGE,
      components: [{ componentArn: component.attrArn }],
      blockDeviceMappings,
      amiTags,
    })
    const machine = new imagebuilder.CfnInfrastructureConfiguration(this, "Machine", {
      name: Fn.join("-", ["nessa-sandbox", props.deploymentId]),
      instanceTypes: ["t4g.small"],
      instanceProfileName: profile.ref,
      subnetId: props.vpc.privateSubnets[0].subnetId,
      securityGroupIds: [props.securityGroup.securityGroupId],
      terminateInstanceOnFailure: true,
      instanceMetadataOptions: { httpTokens: "required", httpPutResponseHopLimit: 1 },
      resourceTags: { [DEPLOYMENT_TAG]: props.deploymentId },
    })
    this.image = new imagebuilder.CfnImage(this, "Image", {
      imageRecipeArn: recipe.attrArn,
      infrastructureConfigurationArn: machine.attrArn,
      imageTestsConfiguration: { imageTestsEnabled: false },
      enhancedImageMetadataEnabled: false,
      deletionSettings: { executionRole: cleanupRole.roleArn },
    })
    this.image.node.addDependency(
      props.vpc.privateSubnets[0].internetConnectivityEstablished,
    )

    const made: CfnResource[] = [
      buildRole.node.defaultChild as CfnResource,
      cleanupRole.node.defaultChild as CfnResource,
      profile,
      component,
      recipe,
      machine,
      this.image,
    ]
    for (const resource of made) resource.cfnOptions.condition = props.builtHere

    for (const [role, policy] of [
      [buildRole, "EC2InstanceProfileForImageBuilder"],
      [buildRole, "AmazonSSMManagedInstanceCore"],
      [cleanupRole, "service-role/EC2ImageBuilderLifecycleExecutionPolicy"],
    ] as const) {
      Validations.of(role).acknowledge({
        id: `AwsSolutions-IAM4[Policy::arn:<AWS::Partition>:iam::aws:policy/${policy}]`,
        reason: "What AWS names for Image Builder, which only works with these.",
      })
    }
  }
}
