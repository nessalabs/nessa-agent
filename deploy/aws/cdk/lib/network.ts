import { aws_ec2 as ec2, type aws_s3 as s3, Validations } from "aws-cdk-lib"
import { Construct } from "constructs"
import { hostImage, IMDS_V2_ONLY } from "./host-image.ts"

const CIDR = "10.42.0.0/16"

const NAT_COMMANDS = [
  "set -eu",
  "echo 'net.ipv4.ip_forward = 1' > /etc/sysctl.d/90-nessa-nat.conf",
  "sysctl --system",
  "until dnf install -y nftables; do sleep 5; done",
  "cat > /etc/sysconfig/nftables.conf <<'RULES'",
  "flush ruleset",
  "table ip nessa_nat {",
  "  chain postrouting {",
  "    type nat hook postrouting priority srcnat;",
  `    ip saddr ${CIDR} ip daddr != ${CIDR} masquerade`,
  "  }",
  "}",
  "RULES",
  "systemctl enable nftables.service",
  "systemctl restart nftables.service",
]

export interface NetworkProps {
  readonly hostImageId: string
  readonly flowLogs: s3.IBucket
}

export class Network extends Construct {
  readonly vpc: ec2.Vpc
  readonly cidr = CIDR

  constructor(scope: Construct, id: string, props: NetworkProps) {
    super(scope, id)

    const natUserData = ec2.UserData.forLinux()
    natUserData.addCommands(...NAT_COMMANDS)
    const nat = ec2.NatProvider.instanceV2({
      instanceType: ec2.InstanceType.of(ec2.InstanceClass.T3, ec2.InstanceSize.NANO),
      machineImage: hostImage(props.hostImageId),
      defaultAllowedTraffic: ec2.NatTrafficDirection.OUTBOUND_ONLY,
      associatePublicIpAddress: true,
      userData: natUserData,
    })

    this.vpc = new ec2.Vpc(this, "Vpc", {
      ipAddresses: ec2.IpAddresses.cidr(CIDR),
      maxAzs: 2,
      natGateways: 1,
      natGatewayProvider: nat,
      restrictDefaultSecurityGroup: false,
      subnetConfiguration: [
        {
          name: "Public",
          subnetType: ec2.SubnetType.PUBLIC,
          cidrMask: 24,
          mapPublicIpOnLaunch: false,
        },
        { name: "Private", subnetType: ec2.SubnetType.PRIVATE_WITH_EGRESS, cidrMask: 24 },
      ],
      gatewayEndpoints: { S3: { service: ec2.GatewayVpcEndpointAwsService.S3 } },
      flowLogs: {
        Rejected: {
          destination: ec2.FlowLogDestination.toS3(props.flowLogs, "vpc-flow/"),
          trafficType: ec2.FlowLogTrafficType.REJECT,
        },
      },
    })

    nat.connections.allowFrom(
      ec2.Peer.ipv4(CIDR),
      ec2.Port.allTraffic(),
      "From the private subnets",
    )
    for (const instance of nat.gatewayInstances) {
      const resource = instance.instance
      resource.addPropertyOverride("MetadataOptions", IMDS_V2_ONLY)
      resource.addPropertyOverride("DisableApiTermination", true)
      resource.addPropertyOverride("BlockDeviceMappings", [
        {
          DeviceName: "/dev/xvda",
          Ebs: { VolumeType: "gp3", VolumeSize: 8, Encrypted: true },
        },
      ])
      const acknowledge = Validations.of(instance)
      acknowledge.acknowledge({
        id: "AwsSolutions-EC26",
        reason: "The root disk is encrypted by the BlockDeviceMappings override above.",
      })
      acknowledge.acknowledge({
        id: "AwsSolutions-EC29",
        reason:
          "Termination protection is set by the DisableApiTermination override above.",
      })
      acknowledge.acknowledge({
        id: "AwsSolutions-EC28",
        reason:
          "The NAT instance only forwards packets. One-minute metrics would cost more than they tell.",
      })
    }
  }
}
