import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import {
  disksOf,
  factsOf,
  groupOf,
  hasPublicAddress,
  kindOf,
  readStack,
  resolved,
  sameSizes,
  shortId,
  sizesOf,
  sizeWords,
  madeFor,
  type AwsResource,
} from "./aws-stack"

const released = readFileSync("deploy/aws/cdk/template/nessa.template.json", "utf8")
const offered = {
  gateway: ["t3.micro", "t3.small", "t3.medium", "t3.large"],
  database: ["db.t4g.micro", "db.t4g.small"],
}

function stackOf(text: string) {
  const stack = readStack(text)
  if (!stack) throw new Error("no stack")
  return stack
}

it("spec_awsdep_020_puts every resource of the released stack in a part and names its kind", () => {
  const { resources } = stackOf(released)
  expect(resources.length).toBeGreaterThan(40)
  expect(
    resources.filter(({ id }) => groupOf(id) === "other").map(({ id }) => id),
  ).toEqual([])
  const unknown = kindOf("AWS::Nessa::Unknown")
  const unnamed = resources.filter(({ kind }) => {
    const { glyph, hue } = kindOf(kind)
    return glyph === unknown.glyph && hue === unknown.hue
  })
  expect([...new Set(unnamed.map(({ kind }) => kind))]).toEqual([])
})

it("spec_awsdep_023_lists no accounts in AWS for a company's own sign-in", () => {
  const stack = stackOf(released)
  const own = madeFor(stack, { company: true, enterprise: true })
  const kept = new Set(own.resources.map(({ id }) => id))
  const left = stack.resources.filter(({ id }) => !kept.has(id))
  expect(left.length).toBe(6)
  expect(left.every(({ kind }) => kind.startsWith("AWS::Cognito::"))).toBe(true)
  expect(
    stack.resources.some(({ id, kind }) => kept.has(id) && kind.includes("Cognito")),
  ).toBe(false)
})

it("spec_awsdep_025_lists the enterprise's open port only for a named enterprise", () => {
  const stack = stackOf(released)
  const ports = (company: boolean, enterprise: boolean) =>
    madeFor(stack, { company, enterprise })
      .resources.filter(({ condition }) => condition === "RunsEnterprise")
      .map((each) => factsOf(stack, each))
  expect(ports(true, false)).toEqual([])
  expect(ports(false, true)).toEqual([])
  expect(ports(true, true).join()).toContain("port 8443")
})

it("spec_awsdep_020_reads the sizes the file was written with", () => {
  expect(sizesOf(stackOf(released), offered)).toEqual({
    gateway: "t3.small",
    database: "db.t4g.micro",
    twoZones: false,
  })
  const file = JSON.parse(released)
  file.Parameters.GatewayInstanceType.Default = "t3.large"
  file.Parameters.DatabaseMultiAz.Default = "true"
  const large = stackOf(JSON.stringify(file))
  expect(sizesOf(large, offered)).toMatchObject({ gateway: "t3.large", twoZones: true })
  const facts = (kind: string) =>
    large.resources
      .filter((each) => each.kind === kind && groupOf(each.id) !== "network")
      .map((each) => factsOf(large, each))
      .join()
  expect(facts("AWS::EC2::Instance")).toContain("t3.large")
  expect(facts("AWS::RDS::DBInstance")).toContain("two zones")
  file.Parameters.GatewayInstanceType.Default = "m9.huge"
  expect(sizesOf(stackOf(JSON.stringify(file)), offered)).toBeUndefined()
})

it("does not read a file that holds no stack", () => {
  for (const text of ["", "null", "[]", "{}", '{"Resources":{}}', '{"Resources":[1]}'])
    expect(readStack(text)).toBeUndefined()
})

const small = stackOf(
  JSON.stringify({
    Parameters: { Size: { Default: "big" }, Zones: { Default: "false" } },
    Conditions: {
      Two: { "Fn::Equals": [{ Ref: "Zones" }, "true"] },
      One: { "Fn::Not": [{ "Fn::Equals": [{ Ref: "Zones" }, "true"] }] },
    },
    Resources: { Thing: { Type: "AWS::Lambda::Function" } },
  }),
)

it("follows a value to the parameter it names, and through a condition", () => {
  expect(resolved(small, { Ref: "Size" })).toBe("big")
  expect(resolved(small, { "Fn::If": ["Two", 2, 1] })).toBe(1)
  expect(resolved(small, { "Fn::If": ["One", { Ref: "Size" }, 1] })).toBe("big")
  expect(resolved(small, { "Fn::If": ["Unknown", 2, 1] })).toBe(1)
  expect(resolved(small, { Ref: "constructor" })).toBeUndefined()
  expect(resolved(small, { "Fn::GetAtt": ["Thing", "Arn"] })).toBeUndefined()
})

it("names a kind it does not know by its own name, also one named like a built-in", () => {
  expect(kindOf("AWS::Lambda::Function").name).toBe("Function")
  for (const kind of ["constructor", "__proto__", "toString"])
    expect(kindOf(kind).name).toBe(kind)
  expect(groupOf("constructor")).toBe("other")
  expect(sizeWords("t3.constructor")).toBe("t3.constructor")
  expect(sizeWords("t3.small")).toBe("t3.small · 2 GB")
})

it("reads disks, a public address and a readable name off a resource", () => {
  const instance: AwsResource = {
    id: "GatewayInstance06DD8DA5",
    kind: "AWS::EC2::Instance",
    kept: false,
    properties: {
      BlockDeviceMappings: [{ Ebs: { VolumeSize: 20 } }, { Ebs: {} }, 3],
      NetworkInterfaces: [{ AssociatePublicIpAddress: true }],
    },
  }
  expect(disksOf(instance)).toEqual([{ gigabytes: 20 }])
  expect(hasPublicAddress(instance)).toBe(true)
  expect(hasPublicAddress({ ...instance, properties: {} })).toBe(false)
  expect(shortId(instance.id)).toBe("GatewayInstance")
  expect(shortId("NessaDataDatabaseSecret28673E20715ff9ad179169fc9ab899b8fe4afcde")).toBe(
    "NessaDataDatabaseSecret",
  )
})

it("tells two choices of sizes apart", () => {
  const sizes = { gateway: "a", database: "b", twoZones: false }
  expect(sameSizes(sizes, { ...sizes })).toBe(true)
  for (const other of [{ gateway: "c" }, { database: "c" }, { twoZones: true }])
    expect(sameSizes(sizes, { ...sizes, ...other })).toBe(false)
})

it("spec_awsdep_020_calls a subnet public only when its routes reach the internet", () => {
  const stack = stackOf(released)
  const said = stack.resources
    .filter(({ kind }) => kind === "AWS::EC2::Subnet")
    .map((subnet) => [subnet.id.includes("Public"), factsOf(stack, subnet)] as const)
  expect(said).toHaveLength(4)
  for (const [open, facts] of said) expect(facts).toContain(open ? "public" : "private")
})
