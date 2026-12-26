import { aws_ec2 as ec2 } from "aws-cdk-lib"
import { Construct } from "constructs"
import { IMDS_V2_ONLY } from "./host-image.ts"
import { SandboxImage, type SandboxImageProps } from "./sandbox-image.ts"

export interface SandboxesProps extends Omit<SandboxImageProps, "securityGroup"> {
  readonly cidr: string
}

export class Sandboxes extends Construct {
  readonly securityGroup: ec2.SecurityGroup
  readonly launchTemplate: ec2.CfnLaunchTemplate
  readonly built: SandboxImage

  constructor(scope: Construct, id: string, props: SandboxesProps) {
    super(scope, id)

    this.securityGroup = new ec2.SecurityGroup(this, "SecurityGroup", {
      vpc: props.vpc,
      description:
        "The sandbox of a team chat, and the build of its image: nothing reaches in, 443 and DNS go out.",
      allowAllOutbound: false,
    })
    this.securityGroup.addEgressRule(
      ec2.Peer.anyIpv4(),
      ec2.Port.tcp(443),
      "The gateway, the blob store and the hosts the runner allows",
    )
    this.securityGroup.addEgressRule(
      ec2.Peer.ipv4(props.cidr),
      ec2.Port.udp(53),
      "The VPC resolver",
    )
    this.securityGroup.addEgressRule(
      ec2.Peer.ipv4(props.cidr),
      ec2.Port.tcp(53),
      "The VPC resolver",
    )

    this.built = new SandboxImage(this, "Image", {
      ...props,
      securityGroup: this.securityGroup,
    })

    this.launchTemplate = new ec2.CfnLaunchTemplate(this, "LaunchTemplate", {
      versionDescription:
        "What every sandbox instance shares. The EC2 provider adds the rest.",
      launchTemplateData: {
        securityGroupIds: [this.securityGroup.securityGroupId],
        instanceInitiatedShutdownBehavior: "stop",
        disableApiTermination: false,
        metadataOptions: {
          httpEndpoint: IMDS_V2_ONLY.HttpEndpoint,
          httpTokens: IMDS_V2_ONLY.HttpTokens,
          httpPutResponseHopLimit: IMDS_V2_ONLY.HttpPutResponseHopLimit,
          instanceMetadataTags: "disabled",
        },
        monitoring: { enabled: false },
      },
    })
  }
}
