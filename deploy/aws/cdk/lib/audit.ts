import {
  aws_budgets as budgets,
  aws_cloudtrail as cloudtrail,
  aws_s3 as s3,
  type CfnCondition,
  Duration,
  RemovalPolicy,
} from "aws-cdk-lib"
import { Construct } from "constructs"

export interface AuditProps {
  readonly adminEmail: string
  readonly monthlyBudgetUsd: number
  readonly hasBudget: CfnCondition
}

export class Audit extends Construct {
  readonly logs: s3.Bucket

  constructor(scope: Construct, id: string, props: AuditProps) {
    super(scope, id)

    this.logs = new s3.Bucket(this, "Logs", {
      blockPublicAccess: s3.BlockPublicAccess.BLOCK_ALL,
      encryption: s3.BucketEncryption.S3_MANAGED,
      enforceSSL: true,
      versioned: true,
      objectOwnership: s3.ObjectOwnership.BUCKET_OWNER_ENFORCED,
      removalPolicy: RemovalPolicy.RETAIN,
      lifecycleRules: [
        {
          expiration: Duration.days(365),
          noncurrentVersionExpiration: Duration.days(30),
          abortIncompleteMultipartUploadAfter: Duration.days(2),
        },
      ],
    })

    new cloudtrail.Trail(this, "Trail", {
      bucket: this.logs,
      s3KeyPrefix: "trail",
      isMultiRegionTrail: true,
      includeGlobalServiceEvents: true,
      enableFileValidation: true,
      sendToCloudWatchLogs: false,
    })

    const budget = new budgets.CfnBudget(this, "Budget", {
      budget: {
        budgetType: "COST",
        timeUnit: "MONTHLY",
        budgetLimit: { amount: props.monthlyBudgetUsd, unit: "USD" },
      },
      notificationsWithSubscribers: [
        {
          notification: {
            comparisonOperator: "GREATER_THAN",
            notificationType: "ACTUAL",
            threshold: 80,
            thresholdType: "PERCENTAGE",
          },
          subscribers: [{ subscriptionType: "EMAIL", address: props.adminEmail }],
        },
      ],
    })
    budget.cfnOptions.condition = props.hasBudget
  }
}
