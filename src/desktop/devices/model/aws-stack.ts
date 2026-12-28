type Json = null | boolean | number | string | readonly Json[] | JsonObject
interface JsonObject {
  readonly [key: string]: Json
}

export interface AwsResource {
  readonly id: string
  readonly kind: string
  readonly properties: JsonObject
  readonly condition?: string
  readonly kept: boolean
}

export interface AwsStack {
  readonly text: string
  readonly resources: readonly AwsResource[]
  readonly defaults: JsonObject
  readonly conditions: JsonObject
}

export interface AwsSizes<G extends string = string, D extends string = string> {
  readonly gateway: G
  readonly database: D
  readonly twoZones: boolean
}

const isObject = (value: unknown): value is JsonObject =>
  typeof value === "object" && value !== null && !Array.isArray(value)

const own = (object: JsonObject, key: string): Json | undefined =>
  Object.hasOwn(object, key) ? object[key] : undefined

const objectIn = (object: JsonObject, key: string): JsonObject => {
  const value = own(object, key)
  return isObject(value) ? value : {}
}

const listIn = (object: JsonObject, key: string): readonly Json[] => {
  const value = own(object, key)
  return Array.isArray(value) ? value : []
}

export function readStack(text: string): AwsStack | undefined {
  let file: unknown
  try {
    file = JSON.parse(text)
  } catch {
    return undefined
  }
  if (!isObject(file)) return undefined
  const resources = Object.entries(objectIn(file, "Resources")).flatMap(([id, value]) => {
    if (!isObject(value)) return []
    const kind = own(value, "Type")
    if (typeof kind !== "string") return []
    const condition = own(value, "Condition")
    return [
      {
        id,
        kind,
        properties: objectIn(value, "Properties"),
        kept: own(value, "DeletionPolicy") === "Retain",
        ...(typeof condition === "string" ? { condition } : {}),
      },
    ]
  })
  if (resources.length === 0) return undefined
  const defaults = Object.fromEntries(
    Object.entries(objectIn(file, "Parameters")).flatMap(([name, parameter]) => {
      const value = isObject(parameter) ? own(parameter, "Default") : undefined
      return value === undefined ? [] : [[name, value]]
    }),
  )
  return { text, resources, defaults, conditions: objectIn(file, "Conditions") }
}

export function resolved(
  stack: AwsStack,
  value: Json | undefined,
): string | number | boolean | undefined {
  if (
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean"
  )
    return value
  if (!isObject(value)) return undefined
  const ref = own(value, "Ref")
  if (typeof ref === "string") return resolved(stack, own(stack.defaults, ref))
  const [condition, met, otherwise] = listIn(value, "Fn::If")
  if (typeof condition !== "string") return undefined
  return resolved(stack, holds(stack, condition) ? met : otherwise)
}

function holds(stack: AwsStack, condition: string): boolean {
  return truth(stack, own(stack.conditions, condition))
}

function truth(stack: AwsStack, value: Json | undefined): boolean {
  if (!isObject(value)) return false
  const [negated] = listIn(value, "Fn::Not")
  if (negated !== undefined) return !truth(stack, negated)
  const [left, right] = listIn(value, "Fn::Equals")
  const a = resolved(stack, left)
  const b = resolved(stack, right)
  return a !== undefined && b !== undefined && String(a) === String(b)
}

export function madeFor(
  stack: AwsStack,
  form: { readonly company: boolean; readonly enterprise: boolean },
): AwsStack {
  const made: Readonly<Record<string, boolean>> = {
    MakesSignIn: !form.company,
    RunsEnterprise: form.company && form.enterprise,
  }
  return {
    ...stack,
    resources: stack.resources.filter(
      ({ condition }) =>
        condition === undefined || !Object.hasOwn(made, condition) || made[condition],
    ),
  }
}

export function sizesOf<G extends string, D extends string>(
  stack: AwsStack,
  offered: { readonly gateway: readonly G[]; readonly database: readonly D[] },
): AwsSizes<G, D> | undefined {
  const gateway = offered.gateway.find(
    (size) => size === own(stack.defaults, "GatewayInstanceType"),
  )
  const database = offered.database.find(
    (size) => size === own(stack.defaults, "DatabaseInstanceClass"),
  )
  if (gateway === undefined || database === undefined) return undefined
  return { gateway, database, twoZones: holds(stack, "IsMultiAz") }
}

export const sameSizes = (a: AwsSizes, b: AwsSizes): boolean =>
  a.gateway === b.gateway && a.database === b.database && a.twoZones === b.twoZones

const memory: Readonly<Record<string, string>> = {
  micro: "1 GB",
  small: "2 GB",
  medium: "4 GB",
  large: "8 GB",
}

export function sizeWords(size: string): string {
  const step = size.split(".").at(-1) ?? ""
  return Object.hasOwn(memory, step) ? `${size} · ${memory[step]}` : size
}

export type AwsHue =
  "compute" | "storage" | "database" | "network" | "security" | "manage" | "sandbox"

export type AwsGlyph =
  | "server"
  | "template"
  | "address"
  | "network"
  | "route"
  | "globe"
  | "shield"
  | "bucket"
  | "database"
  | "key"
  | "lock"
  | "person"
  | "role"
  | "log"
  | "bell"
  | "box"

export type AwsGroupId =
  "gateway" | "sandboxes" | "data" | "sign-in" | "network" | "audit" | "other"

export interface AwsGroup {
  readonly id: AwsGroupId
  readonly name: string
  readonly says: string
  readonly glyph: AwsGlyph
  readonly hue: AwsHue
}

const groups: readonly (AwsGroup & { readonly starts: RegExp })[] = [
  {
    id: "gateway",
    name: "Gateway",
    says: "The server your team connects to, with its address and its own role.",
    glyph: "server",
    hue: "compute",
    starts: /^(Gateway|Enterprise)/,
  },
  {
    id: "sandboxes",
    name: "Sandboxes",
    says: "What a chat’s own server starts from, with no access to your AWS.",
    glyph: "box",
    hue: "sandbox",
    starts: /^Sandboxes/,
  },
  {
    id: "data",
    name: "Data",
    says: "The database, the files, and the keys that encrypt them.",
    glyph: "database",
    hue: "database",
    starts: /^(Nessa)?Data/,
  },
  {
    id: "sign-in",
    name: "Sign-in",
    says: "Who may join. Only people you invite.",
    glyph: "person",
    hue: "security",
    starts: /^SignIn/,
  },
  {
    id: "network",
    name: "Network",
    says: "A private network in two zones.",
    glyph: "network",
    hue: "network",
    starts: /^Network/,
  },
  {
    id: "audit",
    name: "Audit and cost alarm",
    says: "A record of what happens, and an email before the bill surprises you.",
    glyph: "log",
    hue: "manage",
    starts: /^Audit/,
  },
]

const otherGroup: AwsGroup = {
  id: "other",
  name: "Everything else",
  says: "",
  glyph: "template",
  hue: "manage",
}

export const awsGroups: readonly AwsGroup[] = [...groups, otherGroup]

export function groupOf(logicalId: string): AwsGroupId {
  return groups.find(({ starts }) => starts.test(logicalId))?.id ?? "other"
}

export interface AwsKind {
  readonly name: string
  readonly glyph: AwsGlyph
  readonly hue: AwsHue
  readonly says?: string
}

const kind = (name: string, glyph: AwsGlyph, hue: AwsHue, says?: string): AwsKind => ({
  name,
  glyph,
  hue,
  ...(says === undefined ? {} : { says }),
})

const kinds: Readonly<Record<string, AwsKind>> = {
  "AWS::EC2::Instance": kind("Server", "server", "compute"),
  "AWS::EC2::LaunchTemplate": kind(
    "Launch template",
    "template",
    "compute",
    "What every server started from it has in common.",
  ),
  "AWS::EC2::EIP": kind("Fixed public address", "address", "compute"),
  "AWS::EC2::EIPAssociation": kind(
    "Address link",
    "address",
    "compute",
    "Ties the fixed address to its server.",
  ),
  "AWS::EC2::VPC": kind("Private network", "network", "network"),
  "AWS::EC2::Subnet": kind("Subnet", "network", "network"),
  "AWS::EC2::RouteTable": kind("Route table", "route", "network"),
  "AWS::EC2::SubnetRouteTableAssociation": kind("Route table link", "route", "network"),
  "AWS::EC2::Route": kind("Route", "route", "network"),
  "AWS::EC2::InternetGateway": kind("Internet gateway", "globe", "network"),
  "AWS::EC2::VPCGatewayAttachment": kind("Internet gateway link", "globe", "network"),
  "AWS::EC2::SecurityGroup": kind("Firewall", "shield", "network"),
  "AWS::EC2::SecurityGroupIngress": kind("Firewall rule", "shield", "network"),
  "AWS::EC2::VPCEndpoint": kind(
    "Private path to S3",
    "route",
    "network",
    "Files reach S3 without crossing the internet.",
  ),
  "AWS::EC2::FlowLog": kind("Log of refused traffic", "log", "network"),
  "AWS::S3::Bucket": kind("Bucket", "bucket", "storage"),
  "AWS::S3::BucketPolicy": kind(
    "Bucket policy",
    "bucket",
    "storage",
    "Refuses anything that isn’t encrypted on the way.",
  ),
  "AWS::RDS::DBInstance": kind("Postgres database", "database", "database"),
  "AWS::RDS::DBParameterGroup": kind("Database settings", "database", "database"),
  "AWS::RDS::DBSubnetGroup": kind("Database subnets", "database", "database"),
  "AWS::KMS::Key": kind("Encryption key", "key", "security"),
  "AWS::SecretsManager::Secret": kind("Stored secret", "lock", "security"),
  "AWS::SecretsManager::SecretTargetAttachment": kind(
    "Password link",
    "lock",
    "security",
  ),
  "AWS::ImageBuilder::Image": kind(
    "Sandbox image",
    "box",
    "sandbox",
    "What a chat’s own server starts from.",
  ),
  "AWS::ImageBuilder::ImageRecipe": kind(
    "Image recipe",
    "template",
    "sandbox",
    "Ubuntu, and what Nessa adds to it.",
  ),
  "AWS::ImageBuilder::Component": kind(
    "Image step",
    "template",
    "sandbox",
    "Downloads this release’s sandbox and installs it.",
  ),
  "AWS::ImageBuilder::InfrastructureConfiguration": kind(
    "Build server",
    "server",
    "sandbox",
    "A small server that makes the image, and is then deleted.",
  ),
  "AWS::IAM::Role": kind("Role", "role", "security"),
  "AWS::IAM::InstanceProfile": kind("Role on a server", "role", "security"),
  "AWS::Cognito::UserPool": kind("Sign-in directory", "person", "security"),
  "AWS::Cognito::UserPoolDomain": kind("Sign-in page", "person", "security"),
  "AWS::Cognito::UserPoolClient": kind("Sign-in for the app", "person", "security"),
  "AWS::Cognito::UserPoolGroup": kind("Admins group", "person", "security"),
  "AWS::Cognito::UserPoolUser": kind("First admin", "person", "security"),
  "AWS::Cognito::UserPoolUserToGroupAttachment": kind(
    "First admin is an admin",
    "person",
    "security",
  ),
  "AWS::Route53::HostedZone": kind("Private DNS zone", "globe", "network"),
  "AWS::Route53::RecordSet": kind("DNS record", "globe", "network"),
  "AWS::CloudTrail::Trail": kind("Record of account activity", "log", "manage"),
  "AWS::Budgets::Budget": kind("Cost alarm", "bell", "manage"),
}

export function kindOf(type: string): AwsKind {
  const known = Object.hasOwn(kinds, type) ? kinds[type] : undefined
  return known ?? kind(type.split("::").at(-1) ?? type, "template", "manage")
}

export interface AwsDisk {
  readonly gigabytes: number
}

export function disksOf(resource: AwsResource): readonly AwsDisk[] {
  return listIn(resource.properties, "BlockDeviceMappings").flatMap((mapping) => {
    const size = isObject(mapping)
      ? own(objectIn(mapping, "Ebs"), "VolumeSize")
      : undefined
    return typeof size === "number" ? [{ gigabytes: size }] : []
  })
}

export function storedIn(stack: AwsStack, image: AwsResource): readonly AwsDisk[] {
  const [recipe] = listIn(objectIn(image.properties, "ImageRecipeArn"), "Fn::GetAtt")
  return stack.resources.filter(({ id }) => id === recipe).flatMap(disksOf)
}

export function hasPublicAddress(resource: AwsResource): boolean {
  return listIn(resource.properties, "NetworkInterfaces").some(
    (each) => isObject(each) && own(each, "AssociatePublicIpAddress") === true,
  )
}

export function property(
  stack: AwsStack,
  resource: AwsResource,
  name: string,
): string | number | boolean | undefined {
  return resolved(stack, own(resource.properties, name))
}

function openPorts(resource: AwsResource): string {
  const ports = listIn(resource.properties, "SecurityGroupIngress").flatMap((rule) => {
    const port = isObject(rule) ? own(rule, "FromPort") : undefined
    return typeof port === "number" ? [port] : []
  })
  return ports.length === 0
    ? "closed to the internet"
    : `open on ${[...new Set(ports)].join(" and ")}`
}

function refersTo(resource: AwsResource, name: string): string | undefined {
  const value = own(resource.properties, name)
  const ref = isObject(value) ? own(value, "Ref") : undefined
  return typeof ref === "string" ? ref : undefined
}

function reachesOut({ resources }: AwsStack, subnet: string): boolean {
  const tables = resources.flatMap((resource) =>
    resource.kind === "AWS::EC2::SubnetRouteTableAssociation" &&
    refersTo(resource, "SubnetId") === subnet
      ? (refersTo(resource, "RouteTableId") ?? [])
      : [],
  )
  return resources.some(
    (resource) =>
      resource.kind === "AWS::EC2::Route" &&
      refersTo(resource, "GatewayId") !== undefined &&
      tables.includes(refersTo(resource, "RouteTableId") ?? ""),
  )
}

function told(stack: AwsStack, resource: AwsResource): readonly (string | undefined)[] {
  const text = (name: string, words: (value: string) => string = (value) => value) => {
    const value = property(stack, resource, name)
    return value === undefined ? undefined : words(String(value))
  }
  switch (resource.kind) {
    case "AWS::EC2::Instance":
      return [
        text("InstanceType"),
        ...disksOf(resource).map(({ gigabytes }) => `${gigabytes} GB disk`),
      ]
    case "AWS::EC2::VPC":
      return [text("CidrBlock")]
    case "AWS::EC2::Subnet":
      return [text("CidrBlock"), reachesOut(stack, resource.id) ? "public" : "private"]
    case "AWS::RDS::DBInstance":
      return [
        text("EngineVersion", (value) => `Postgres ${value}`),
        text("DBInstanceClass"),
        text("AllocatedStorage", (value) => `${value} GB`),
        property(stack, resource, "MultiAZ") === true ? "two zones" : undefined,
        text("BackupRetentionPeriod", (value) => `${value} days of backups`),
      ]
    case "AWS::KMS::Key":
      return [
        property(stack, resource, "EnableKeyRotation") === true
          ? "changes every year"
          : undefined,
      ]
    case "AWS::EC2::SecurityGroup":
      return [openPorts(resource)]
    case "AWS::EC2::SecurityGroupIngress":
      return [text("FromPort", (value) => `port ${value}`)]
    case "AWS::EC2::Route":
      return [
        text("DestinationCidrBlock", (value) =>
          value === "0.0.0.0/0" ? "to the internet" : `to ${value}`,
        ),
      ]
    case "AWS::Budgets::Budget": {
      const amount = resolved(
        stack,
        own(objectIn(objectIn(resource.properties, "Budget"), "BudgetLimit"), "Amount"),
      )
      return [amount === undefined ? undefined : `$${amount} a month`]
    }
    default:
      return []
  }
}

export function shortId(logicalId: string): string {
  return logicalId
    .replace(/[0-9A-F]{8}[0-9a-f]{32}$/, "")
    .replace(/[0-9A-F]{8}$/, "")
    .replace(/[0-9a-f]{40}$/, "")
}

export function factsOf(stack: AwsStack, resource: AwsResource): string {
  const facts = told(stack, resource).filter((fact) => fact !== undefined)
  if (resource.condition === "HasHostedZone")
    facts.push("only if Route 53 holds your address")
  if (facts.length > 0) return facts.join(" · ")
  return kindOf(resource.kind).says ?? shortId(resource.id)
}
