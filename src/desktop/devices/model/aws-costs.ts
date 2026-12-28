import table from "./aws-prices.json"
import {
  disksOf,
  groupOf,
  hasPublicAddress,
  property,
  storedIn,
  type AwsGlyph,
  type AwsGroupId,
  type AwsHue,
  type AwsResource,
  type AwsStack,
} from "./aws-stack"

export interface AwsPrices {
  readonly servers: Readonly<Record<string, number>>
  readonly sandbox: number | null
  readonly snapshot: number
  readonly database: Readonly<Record<string, number>>
  readonly databaseTwoZones: Readonly<Record<string, number>>
  readonly databaseStorage: number
  readonly databaseStorageTwoZones: number
  readonly disk: number
  readonly address: number
  readonly files: number
  readonly trafficOut: number
  readonly key: number
  readonly secret: number
  readonly zone: number
}

export const pricesRead = table.read

const regions: Readonly<Record<string, AwsPrices>> = table.regions

export function pricesIn(region: string): AwsPrices | undefined {
  return Object.hasOwn(regions, region) ? regions[region] : undefined
}

export const HOURS_A_MONTH = 730
export const FREE_TRAFFIC_GB = 100

export interface AwsUse {
  readonly files: number
  readonly traffic: number
  readonly sandboxHours: number
}

export const firstUse: AwsUse = { files: 20, traffic: 50, sandboxHours: 100 }

export const MOST_COUNT = 50_000

export function counted(typed: string): number {
  const digits = typed.replace(/\D/g, "")
  return Math.min(MOST_COUNT, digits === "" ? 0 : Number(digits))
}

export interface AwsCost {
  readonly group: AwsGroupId
  readonly resource?: string
  readonly what: string
  readonly how: string
  readonly amount: number
  readonly glyph?: AwsGlyph
  readonly hue?: AwsHue
}

export interface AwsEstimate {
  readonly costs: readonly AwsCost[]
  readonly unpriced: readonly string[]
  readonly otherSizes: boolean
}

export const total = (costs: readonly AwsCost[]): number =>
  costs.reduce((sum, { amount }) => sum + amount, 0)

export function dollars(amount: number): string {
  if (amount === 0) return "$0"
  return amount < 10 ? `$${amount.toFixed(2)}` : `$${Math.round(amount)}`
}

export const roundDollars = (amount: number): string => `$${Math.round(amount)}`

export function monthly({ costs, unpriced }: AwsEstimate): string {
  const amount = roundDollars(total(costs))
  return unpriced.length === 0 ? amount : `over ${amount}`
}

const rate = (price: number): string => `$${Number(price.toFixed(5))}`

interface Charge {
  readonly what: string
  readonly units: number
  readonly unit: string
  readonly price: number | undefined
  readonly otherSizes?: boolean
}

const hourly = (what: string, price: number | undefined): Charge => ({
  what,
  units: HOURS_A_MONTH,
  unit: "h",
  price,
})

const sized = (
  what: string,
  prices: Readonly<Record<string, number>>,
  size: string | number | boolean | undefined,
): Charge => ({
  ...hourly(
    what,
    typeof size === "string" && Object.hasOwn(prices, size) ? prices[size] : undefined,
  ),
  otherSizes: Object.keys(prices).length > 0,
})

function charges(
  stack: AwsStack,
  resource: AwsResource,
  prices: AwsPrices,
): readonly Charge[] {
  const value = (name: string) => property(stack, resource, name)
  switch (resource.kind) {
    case "AWS::EC2::Instance":
      return [
        sized("Server", prices.servers, value("InstanceType")),
        ...disksOf(resource).map(({ gigabytes }) => ({
          what: "Disk",
          units: gigabytes,
          unit: "GB",
          price: prices.disk,
        })),
        ...(hasPublicAddress(resource) ? [hourly("Public address", prices.address)] : []),
      ]
    case "AWS::ImageBuilder::Image":
      return storedIn(stack, resource).map(({ gigabytes }) => ({
        what: "Stored image",
        units: gigabytes,
        unit: "GB",
        price: prices.snapshot,
      }))
    case "AWS::EC2::EIP":
      return [hourly("Address", prices.address)]
    case "AWS::RDS::DBInstance": {
      const two = value("MultiAZ") === true
      return [
        sized(
          "Database",
          two ? prices.databaseTwoZones : prices.database,
          value("DBInstanceClass"),
        ),
        {
          what: "Storage",
          units: Number(value("AllocatedStorage") ?? 0),
          unit: "GB",
          price: two ? prices.databaseStorageTwoZones : prices.databaseStorage,
        },
      ]
    }
    case "AWS::KMS::Key":
      return [{ what: "Encryption key", units: 1, unit: "key", price: prices.key }]
    case "AWS::SecretsManager::Secret":
      return [{ what: "Stored password", units: 1, unit: "secret", price: prices.secret }]
    case "AWS::Route53::HostedZone":
      return [{ what: "Private DNS zone", units: 1, unit: "zone", price: prices.zone }]
    default:
      return []
  }
}

export function estimate(
  stack: AwsStack,
  prices: AwsPrices | undefined,
  use: AwsUse,
): AwsEstimate | undefined {
  if (prices === undefined) return undefined
  const costs: AwsCost[] = []
  const unpriced: string[] = []
  let otherSizes = true
  for (const resource of stack.resources)
    for (const { what, units, unit, price, otherSizes: more } of charges(
      stack,
      resource,
      prices,
    )) {
      if (price === undefined) {
        unpriced.push(what)
        otherSizes &&= more === true
        continue
      }
      costs.push({
        group: groupOf(resource.id),
        resource: resource.id,
        what,
        how: `${units} ${unit} × ${rate(price)}`,
        amount: units * price,
      })
    }
  const startsSandboxes = stack.resources.some(({ id }) => groupOf(id) === "sandboxes")
  if (startsSandboxes && use.sandboxHours > 0) {
    if (prices.sandbox === null) {
      unpriced.push("Servers for chats")
      otherSizes = false
    } else
      costs.push({
        group: "sandboxes",
        what: "Servers for chats",
        how: `${use.sandboxHours} h × ${rate(prices.sandbox)}`,
        amount: use.sandboxHours * prices.sandbox,
        glyph: "server",
        hue: "sandbox",
      })
  }
  const paid = Math.max(0, use.traffic - FREE_TRAFFIC_GB)
  costs.push(
    {
      group: "data",
      what: "Files in S3",
      how: `${use.files} GB × ${rate(prices.files)}`,
      amount: use.files * prices.files,
      glyph: "bucket",
      hue: "storage",
    },
    {
      group: "network",
      what: "Traffic to the internet",
      how:
        paid === 0
          ? `within the free ${FREE_TRAFFIC_GB} GB`
          : `${paid} GB × ${rate(prices.trafficOut)}`,
      amount: paid * prices.trafficOut,
      glyph: "globe",
      hue: "network",
    },
  )
  return { costs, unpriced: [...new Set(unpriced)], otherSizes }
}
