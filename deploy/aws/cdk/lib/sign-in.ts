import { readFileSync } from "node:fs"
import {
  aws_cognito as cognito,
  type CfnCondition,
  CfnResource,
  Duration,
  Fn,
  RemovalPolicy,
  Stack,
  Validations,
} from "aws-cdk-lib"
import { Construct } from "constructs"
import { ADMIN_GROUP } from "./names.ts"

const HOSTED_RETURN = JSON.parse(
  readFileSync(
    new URL("../../../../protocol/defaults/hosted-sign-in-return.json", import.meta.url),
    "utf8",
  ),
) as {
  readonly loopbackHost: string
  readonly loopbackPort: number
  readonly callbackPath: string
  readonly registeredReturns: readonly string[]
}

const DESKTOP_LOOPBACK_CALLBACK = `http://${HOSTED_RETURN.loopbackHost}:${HOSTED_RETURN.loopbackPort}${HOSTED_RETURN.callbackPath}`

export interface SignInProps {
  readonly gatewayAddress: string
  readonly adminEmail: string
  readonly made: CfnCondition
}

export class SignIn extends Construct {
  readonly pool: cognito.UserPool
  readonly client: cognito.UserPoolClient
  readonly issuer: string
  readonly hostedDomain: string

  constructor(scope: Construct, id: string, props: SignInProps) {
    super(scope, id)
    const stack = Stack.of(this)

    this.pool = new cognito.UserPool(this, "People", {
      selfSignUpEnabled: false,
      signInAliases: { email: true },
      signInCaseSensitive: false,
      autoVerify: { email: true },
      standardAttributes: {
        email: { required: true, mutable: true },
        fullname: { required: false, mutable: true },
      },
      passwordPolicy: {
        minLength: 12,
        requireLowercase: true,
        requireUppercase: true,
        requireDigits: true,
        requireSymbols: true,
        tempPasswordValidity: Duration.days(7),
      },
      mfa: cognito.Mfa.OPTIONAL,
      mfaSecondFactor: { otp: true, sms: false },
      accountRecovery: cognito.AccountRecovery.EMAIL_ONLY,
      userInvitation: {
        emailSubject: "You are invited to Nessa",
        emailBody: `You are invited to your team's Nessa gateway at ${props.gatewayAddress}. In Nessa, open Settings, then Teams, choose Join a team, and enter that address. Sign in as {username} with the one-time password {####}`,
      },
      deletionProtection: true,
      removalPolicy: RemovalPolicy.RETAIN,
    })

    const pool = Validations.of(this.pool)
    pool.acknowledge({
      id: "AwsSolutions-COG2",
      reason:
        "People may turn on an authenticator app. Requiring it is the team's choice, made in the pool.",
    })
    pool.acknowledge({
      id: "AwsSolutions-COG8",
      reason:
        "The Plus plan is billed per person. The pool is invite only and a team can raise the plan.",
    })

    const domain = this.pool.addDomain("Domain", {
      cognitoDomain: {
        domainPrefix: Fn.join("-", ["nessa", Fn.select(2, Fn.split("/", stack.stackId))]),
      },
      managedLoginVersion: cognito.ManagedLoginVersion.CLASSIC_HOSTED_UI,
    })
    this.hostedDomain = `${domain.domainName}.auth.${stack.region}.amazoncognito.com`

    this.client = this.pool.addClient("Apps", {
      generateSecret: false,
      authFlows: {},
      oAuth: {
        flows: { authorizationCodeGrant: true },
        scopes: [
          cognito.OAuthScope.OPENID,
          cognito.OAuthScope.EMAIL,
          cognito.OAuthScope.PROFILE,
        ],
        callbackUrls: [
          ...HOSTED_RETURN.registeredReturns.map((address) =>
            address
              .replace("{loopback}", DESKTOP_LOOPBACK_CALLBACK)
              .replace("{gateway}", props.gatewayAddress),
          ),
        ],
      },
      supportedIdentityProviders: [cognito.UserPoolClientIdentityProvider.COGNITO],
      preventUserExistenceErrors: true,
      enableTokenRevocation: true,
      idTokenValidity: Duration.minutes(60),
      accessTokenValidity: Duration.minutes(60),
      refreshTokenValidity: Duration.days(30),
    })

    const client = this.client.node.defaultChild as cognito.CfnUserPoolClient
    client.explicitAuthFlows = ["ALLOW_REFRESH_TOKEN_AUTH"]

    const admins = new cognito.CfnUserPoolGroup(this, "Admins", {
      userPoolId: this.pool.userPoolId,
      groupName: ADMIN_GROUP,
      description: "People who administer this Nessa gateway.",
    })
    const firstAdmin = new cognito.CfnUserPoolUser(this, "FirstAdmin", {
      userPoolId: this.pool.userPoolId,
      username: props.adminEmail,
      desiredDeliveryMediums: ["EMAIL"],
      userAttributes: [
        { name: "email", value: props.adminEmail },
        { name: "email_verified", value: "true" },
      ],
    })
    const membership = new cognito.CfnUserPoolUserToGroupAttachment(
      this,
      "FirstAdminIsAdmin",
      {
        userPoolId: this.pool.userPoolId,
        groupName: ADMIN_GROUP,
        username: props.adminEmail,
      },
    )
    membership.addResourceDependency(admins)
    membership.addResourceDependency(firstAdmin)
    firstAdmin.applyRemovalPolicy(RemovalPolicy.RETAIN)

    this.issuer = `https://cognito-idp.${stack.region}.amazonaws.com/${this.pool.userPoolId}`
    for (const child of this.node.findAll())
      if (child instanceof CfnResource) child.cfnOptions.condition = props.made
  }
}
