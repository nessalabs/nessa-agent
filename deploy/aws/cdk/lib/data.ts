import {
  aws_ec2 as ec2,
  aws_kms as kms,
  aws_rds as rds,
  aws_s3 as s3,
  aws_secretsmanager as secretsmanager,
  type CfnCondition,
  Duration,
  Fn,
  RemovalPolicy,
  Validations,
} from "aws-cdk-lib"
import { Construct } from "constructs"

export interface DataProps {
  readonly vpc: ec2.IVpc
  readonly accessLogs: s3.IBucket
  readonly databaseInstanceClass: string
  readonly isMultiAz: CfnCondition
}

export class Data extends Construct {
  readonly cellKey: kms.Key
  readonly organizationKey: kms.Key
  readonly blobs: s3.Bucket
  readonly database: rds.DatabaseInstance
  readonly databaseSecurityGroup: ec2.SecurityGroup
  readonly databaseSecretArn: string

  constructor(scope: Construct, id: string, props: DataProps) {
    super(scope, id)

    this.cellKey = new kms.Key(this, "CellKey", {
      description: "The Nessa cell key: blobs at rest and the cell's wrapped secrets.",
      enableKeyRotation: true,
      pendingWindow: Duration.days(30),
      removalPolicy: RemovalPolicy.RETAIN,
    })

    this.organizationKey = new kms.Key(this, "OrganizationKey", {
      description:
        "The Nessa organization key: the deployment's wrapped secrets and its signing key.",
      enableKeyRotation: true,
      pendingWindow: Duration.days(30),
      removalPolicy: RemovalPolicy.RETAIN,
    })

    this.blobs = new s3.Bucket(this, "Blobs", {
      blockPublicAccess: s3.BlockPublicAccess.BLOCK_ALL,
      encryption: s3.BucketEncryption.KMS,
      encryptionKey: this.cellKey,
      bucketKeyEnabled: true,
      enforceSSL: true,
      versioned: true,
      objectOwnership: s3.ObjectOwnership.BUCKET_OWNER_ENFORCED,
      removalPolicy: RemovalPolicy.RETAIN,
      serverAccessLogsBucket: props.accessLogs,
      serverAccessLogsPrefix: "blobs-access/",
      lifecycleRules: [
        {
          noncurrentVersionExpiration: Duration.days(30),
          abortIncompleteMultipartUploadAfter: Duration.days(2),
        },
      ],
    })

    this.databaseSecurityGroup = new ec2.SecurityGroup(this, "DatabaseSecurityGroup", {
      vpc: props.vpc,
      description: "Postgres, reached only by the gateway.",
      allowAllOutbound: false,
    })

    const parameters = new rds.ParameterGroup(this, "DatabaseParameters", {
      engine: rds.DatabaseInstanceEngine.postgres({
        version: rds.PostgresEngineVersion.VER_17_9,
      }),
      parameters: { "rds.force_ssl": "1" },
    })

    this.database = new rds.DatabaseInstance(this, "Database", {
      engine: rds.DatabaseInstanceEngine.postgres({
        version: rds.PostgresEngineVersion.VER_17_9,
      }),
      vpc: props.vpc,
      vpcSubnets: { subnetType: ec2.SubnetType.PRIVATE_WITH_EGRESS },
      securityGroups: [this.databaseSecurityGroup],
      parameterGroup: parameters,
      databaseName: "nessa",
      credentials: rds.Credentials.fromGeneratedSecret("nessa", {
        excludeCharacters: "/@\" '%:?#&=+",
      }),
      allocatedStorage: 20,
      storageType: rds.StorageType.GP3,
      storageEncrypted: true,
      publiclyAccessible: false,
      backupRetention: Duration.days(7),
      copyTagsToSnapshot: true,
      deletionProtection: true,
      autoMinorVersionUpgrade: true,
      removalPolicy: RemovalPolicy.RETAIN,
    })
    const resource = this.database.node.defaultChild as rds.CfnDBInstance
    resource.addPropertyOverride("DBInstanceClass", props.databaseInstanceClass)
    resource.addPropertyOverride(
      "MultiAZ",
      Fn.conditionIf(props.isMultiAz.logicalId, true, false),
    )
    const secret = this.database.secret!
    for (const child of this.database.node.findAll()) {
      if (child instanceof secretsmanager.CfnSecret)
        child.applyRemovalPolicy(RemovalPolicy.RETAIN)
    }
    this.databaseSecretArn = secret.secretArn
    const database = Validations.of(this.database)
    database.acknowledge({
      id: "AwsSolutions-SMG4",
      reason:
        "The gateway reads the password once at start. Rotation waits for a gateway that reads it again when a login fails.",
    })
    database.acknowledge({
      id: "AwsSolutions-RDS3",
      reason:
        "The DatabaseMultiAz parameter turns the standby on. A small team starts without it.",
    })
    database.acknowledge({
      id: "AwsSolutions-RDS11",
      reason:
        "Only the gateway's security group reaches the database, so the port number hides nothing.",
    })
  }
}
