#!/usr/bin/env node
import { readFileSync, writeFileSync } from "node:fs"
import { Readable } from "node:stream"
import { createInterface } from "node:readline"
import { fileURLToPath } from "node:url"

const LISTS = "https://pricing.us-east-1.amazonaws.com/offers/v1.0/aws"
const CONTRACT = new URL("../protocol/product/v1.json", import.meta.url)
const REGIONS = new URL("../crates/nessa-aws-setup/src/domain/region.rs", import.meta.url)
const SANDBOXES = new URL(
  "../crates/nessa-sandbox/src/infrastructure/ec2.rs",
  import.meta.url,
)
const OUT = new URL("../src/desktop/devices/model/aws-prices.json", import.meta.url)
const AT_ONCE = 4

export function cells(line) {
  const found = []
  for (const match of line.matchAll(/(?:^|,)(?:"((?:[^"]|"")*)"|([^,]*))/g))
    found.push(match[1] === undefined ? match[2] : match[1].replaceAll('""', '"'))
  return found
}

export async function rows(lines, wanted) {
  let names
  const found = []
  for await (const line of lines) {
    if (names === undefined) {
      if (line.startsWith('"SKU"')) names = cells(line)
      continue
    }
    if (!wanted(line)) continue
    const values = cells(line)
    found.push(Object.fromEntries(names.map((name, at) => [name, values[at] ?? ""])))
  }
  return found
}

const priced = (row) =>
  row.TermType === "OnDemand" &&
  row.Currency === "USD" &&
  row.StartingRange === "0" &&
  Number(row.PricePerUnit) > 0
const ends = (usage) => (row) => row.usageType.replace(/^[A-Z]+\d*-/, "") === usage

function one(found, what) {
  const prices = new Set(found.filter(priced).map((row) => Number(row.PricePerUnit)))
  if (prices.size !== 1)
    throw new Error(`${what} has ${prices.size} prices: ${[...prices].join(", ")}`)
  return [...prices][0]
}

function each(sizes, found, sizeOf) {
  const listed = {}
  for (const size of sizes) {
    const own = found.filter((row) => sizeOf(row) === size)
    if (own.some(priced)) listed[size] = one(own, size)
  }
  return listed
}

export function servers(found, sizes) {
  return each(
    sizes,
    found.filter(
      (row) =>
        row["Operating System"] === "Linux" &&
        row["Pre Installed S/W"] === "NA" &&
        row.Tenancy === "Shared" &&
        row.CapacityStatus === "Used" &&
        row.operation === "RunInstances",
    ),
    (row) => row["Instance Type"],
  )
}

export function databases(found, sizes, zones) {
  return each(
    sizes,
    found.filter(
      (row) =>
        row["Database Engine"] === "PostgreSQL" &&
        row["Deployment Option"] === zones &&
        !row.PriceDescription.includes("Extended"),
    ),
    (row) => row["Instance Type"],
  )
}

async function list(service, region, wanted) {
  const at = region === undefined ? "" : `/${region}`
  const answer = await fetch(`${LISTS}/${service}/current${at}/index.csv`)
  if (!answer.ok) throw new Error(`${service} ${region ?? ""} answered ${answer.status}`)
  const lines = createInterface({
    input: Readable.fromWeb(answer.body),
    crlfDelay: Infinity,
  })
  return rows(lines, wanted)
}

const sizesOf = (contract, name) => contract.$defs[name].enum

export function smallestSandbox(source) {
  const sizes = [...source.matchAll(/\((\d+), (\d+), "([a-z0-9.]+)"\)/g)]
  if (sizes.length === 0) throw new Error("no sandbox sizes found")
  return sizes.sort((a, b) => a[1] - b[1] || a[2] - b[2])[0][3]
}

async function region(id, sizes, shared) {
  const ec2 = await list(
    "AmazonEC2",
    id,
    (line) =>
      line.includes("EBS:VolumeUsage.gp3") ||
      line.includes('EBS:SnapshotUsage"') ||
      (line.includes('"Linux"') &&
        [...sizes.gateway, sizes.sandbox].some((size) => line.includes(`"${size}"`))),
  )
  const rds = await list(
    "AmazonRDS",
    id,
    (line) =>
      line.includes("GP3-Storage") ||
      sizes.database.some((size) => line.includes(`"${size}"`)),
  )
  const s3 = await list("AmazonS3", id, (line) => line.includes("TimedStorage-ByteHrs"))
  const vpc = await list("AmazonVPC", id, (line) => line.includes("PublicIPv4:InUse"))
  const transfer = await list("AWSDataTransfer", id, (line) =>
    line.includes("DataTransfer-Out-Bytes"),
  )
  const storage = (option) =>
    one(
      rds.filter(
        (row) =>
          /GP3-Storage$/.test(row.usageType) &&
          ["PostgreSQL", "Any"].includes(row["Database Engine"]) &&
          row["Deployment Option"] === option,
      ),
      `${id} database storage`,
    )
  const own = (found) => found.filter((row) => row["Region Code"] === id)
  return {
    servers: servers(ec2, sizes.gateway),
    sandbox: servers(ec2, [sizes.sandbox])[sizes.sandbox] ?? null,
    snapshot: one(ec2.filter(ends("EBS:SnapshotUsage")), `${id} snapshot`),
    database: databases(rds, sizes.database, "Single-AZ"),
    databaseTwoZones: databases(rds, sizes.database, "Multi-AZ"),
    databaseStorage: storage("Single-AZ"),
    databaseStorageTwoZones: storage("Multi-AZ"),
    disk: one(ec2.filter(ends("EBS:VolumeUsage.gp3")), `${id} disk`),
    address: one(vpc.filter(ends("PublicIPv4:InUseAddress")), `${id} address`),
    files: one(
      s3.filter(
        (row) =>
          ends("TimedStorage-ByteHrs")(row) &&
          row["Volume Type"] === "Standard" &&
          !row.operation,
      ),
      `${id} files`,
    ),
    trafficOut: one(
      transfer.filter(
        (row) =>
          ends("DataTransfer-Out-Bytes")(row) && row["Transfer Type"] === "AWS Outbound",
      ),
      `${id} traffic`,
    ),
    key: one(
      own(shared.keys).filter((row) => /KMS-Keys$/.test(row.usageType)),
      `${id} key`,
    ),
    secret: one(
      own(shared.secrets).filter((row) =>
        /AWSSecretsManager-Secrets?$/.test(row.usageType),
      ),
      `${id} secret`,
    ),
    zone: shared.zone,
  }
}

async function main() {
  const contract = JSON.parse(readFileSync(CONTRACT, "utf8"))
  const sizes = {
    gateway: sizesOf(contract, "AwsGatewaySize"),
    database: sizesOf(contract, "AwsDatabaseSize"),
    sandbox: smallestSandbox(readFileSync(SANDBOXES, "utf8")),
  }
  const ids = [...readFileSync(REGIONS, "utf8").matchAll(/"([a-z]+-[a-z]+-\d)"/g)].map(
    (match) => match[1],
  )
  const shared = {
    keys: await list("awskms", undefined, (line) => line.includes("KMS-Keys")),
    secrets: await list("AWSSecretsManager", undefined, (line) =>
      line.includes("AWSSecretsManager-Secret"),
    ),
    zone: one(
      (
        await list("AmazonRoute53", undefined, (line) => line.includes("HostedZone"))
      ).filter((row) => row.usageType === "HostedZone"),
      "DNS zone",
    ),
  }
  const waiting = [...new Set(ids)].sort()
  const regions = {}
  await Promise.all(
    Array.from({ length: AT_ONCE }, async () => {
      for (let id = waiting.shift(); id !== undefined; id = waiting.shift()) {
        regions[id] = await region(id, sizes, shared)
        console.error(id)
      }
    }),
  )
  const sorted = Object.fromEntries(
    Object.entries(regions).sort(([a], [b]) => (a < b ? -1 : 1)),
  )
  const read = new Date().toISOString().slice(0, 10)
  writeFileSync(OUT, `${JSON.stringify({ read, regions: sorted }, null, 2)}\n`)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main()
