import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { databases, rows, servers, smallestSandbox } from "./aws-prices.mjs"

const names = [
  "SKU",
  "TermType",
  "PriceDescription",
  "StartingRange",
  "PricePerUnit",
  "Currency",
  "Instance Type",
  "Tenancy",
  "Operating System",
  "operation",
  "CapacityStatus",
  "Pre Installed S/W",
  "Database Engine",
  "Deployment Option",
]

const server = {
  SKU: "a",
  TermType: "OnDemand",
  PriceDescription: 'one "small" server, by the hour',
  StartingRange: "0",
  PricePerUnit: "0.0208",
  Currency: "USD",
  "Instance Type": "t3.small",
  Tenancy: "Shared",
  "Operating System": "Linux",
  operation: "RunInstances",
  CapacityStatus: "Used",
  "Pre Installed S/W": "NA",
}
const database = {
  ...server,
  "Instance Type": "db.t4g.micro",
  "Database Engine": "PostgreSQL",
  "Deployment Option": "Single-AZ",
}

const line = (values) =>
  values.map((value) => `"${String(value).replaceAll('"', '""')}"`).join(",")

async function* file(...each) {
  yield '"FormatVersion","v1.0"'
  yield line(names)
  for (const row of each) yield line(names.map((name) => row[name] ?? ""))
}

test("reads a price file by its column names, commas and quotes included", async () => {
  const read = await rows(file(server, { ...server, SKU: "b" }), (text) =>
    text.startsWith('"a"'),
  )
  assert.equal(read.length, 1)
  assert.equal(read[0].PriceDescription, 'one "small" server, by the hour')
  assert.equal(read[0]["Instance Type"], "t3.small")
})

test("takes the plain hourly price of a server and leaves the others out", () => {
  const others = [
    { ...server, TermType: "Reserved", PricePerUnit: "0.01" },
    { ...server, "Operating System": "Windows", PricePerUnit: "0.03" },
    { ...server, "Pre Installed S/W": "SQL Std", PricePerUnit: "0.5" },
    { ...server, Tenancy: "Dedicated", PricePerUnit: "0.04" },
    { ...server, CapacityStatus: "UnusedCapacityReservation", PricePerUnit: "0.05" },
  ]
  assert.deepEqual(servers([server, ...others], ["t3.small", "t3.large"]), {
    "t3.small": 0.0208,
  })
})

test("stops at two prices for one size instead of choosing", () => {
  assert.throws(
    () => servers([server, { ...server, PricePerUnit: "0.03" }], ["t3.small"]),
    /2 prices/,
  )
})

test("keeps a database with a standby apart from one without", () => {
  const found = [
    database,
    { ...database, "Deployment Option": "Multi-AZ", PricePerUnit: "0.04" },
    { ...database, PriceDescription: "Extended Support", PricePerUnit: "0.1" },
    { ...database, "Database Engine": "MySQL", PricePerUnit: "0.2" },
  ]
  assert.deepEqual(databases(found, ["db.t4g.micro"], "Single-AZ"), {
    "db.t4g.micro": 0.0208,
  })
  assert.deepEqual(databases(found, ["db.t4g.micro"], "Multi-AZ"), {
    "db.t4g.micro": 0.04,
  })
})

test("[AWSIMG-008|test|the-size-a-chat-starts-on] the sandbox price is that of the provider's smallest size", () => {
  const source = readFileSync("crates/nessa-sandbox/src/infrastructure/ec2.rs", "utf8")
  assert.equal(smallestSandbox(source), "c7g.medium")
  assert.throws(() => smallestSandbox(""), /no sandbox sizes/)
})
