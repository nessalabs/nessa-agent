import {
  Aws,
  aws_ec2 as ec2,
  aws_iam as iam,
  aws_secretsmanager as secretsmanager,
  Fn,
  RemovalPolicy,
  Validations,
  type CfnCondition,
  type IResolvable,
} from "aws-cdk-lib"
import { Construct } from "constructs"
import { ENTERPRISE_PORT } from "./names.ts"

export class Enterprise extends Construct {
  readonly identitySecretArn: string
  readonly policy: IResolvable
  readonly #runs: CfnCondition

  constructor(scope: Construct, id: string, runs: CfnCondition) {
    super(scope, id)
    this.#runs = runs
    const identity = new secretsmanager.CfnSecret(this, "Identity", {
      description:
        "The enterprise server's key and certificate. Every organization that joined trusts this one.",
      secretString: "none",
    })
    identity.cfnOptions.condition = runs
    identity.applyRemovalPolicy(RemovalPolicy.RETAIN)
    Validations.of(identity).acknowledge({
      id: "AwsSolutions-SMG4",
      reason:
        "The organizations that joined trust this certificate, so replacing it is a step they take part in.",
    })
    this.identitySecretArn = Fn.conditionIf(runs.logicalId, identity.ref, "").toString()
    this.policy = Fn.conditionIf(
      runs.logicalId,
      {
        PolicyName: "enterprise",
        PolicyDocument: new iam.PolicyDocument({
          statements: [
            new iam.PolicyStatement({
              sid: "KeepTheEnterpriseIdentity",
              actions: ["secretsmanager:GetSecretValue", "secretsmanager:PutSecretValue"],
              resources: [identity.ref],
            }),
          ],
        }),
      },
      Aws.NO_VALUE,
    )
  }

  openTo(gateway: ec2.ISecurityGroup) {
    const ingress = new ec2.CfnSecurityGroupIngress(this, "Ingress", {
      groupId: gateway.securityGroupId,
      ipProtocol: "tcp",
      fromPort: ENTERPRISE_PORT,
      toPort: ENTERPRISE_PORT,
      cidrIp: "0.0.0.0/0",
      description: "The enterprise's other organizations",
    })
    ingress.cfnOptions.condition = this.#runs
    Validations.of(ingress).acknowledge({
      id: "AwsSolutions-EC23",
      reason:
        "The gateways of the other organizations reach the enterprise server from anywhere. It lets in only an organization it holds, or one with an invite.",
    })
  }
}
