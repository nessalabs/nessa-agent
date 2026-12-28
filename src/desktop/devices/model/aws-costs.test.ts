import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import {
  dollars,
  estimate,
  firstUse,
  counted,
  monthly,
  MOST_COUNT,
  pricesIn,
  pricesRead,
  total,
  type AwsPrices,
} from "./aws-costs"
import table from "./aws-prices.json"
import { readStack, type AwsStack } from "./aws-stack"

const released = readStack(
  readFileSync("deploy/aws/cdk/template/nessa.template.json", "utf8"),
)
if (!released) throw new Error("no stack")

const prices: AwsPrices = {
  servers: { "t3.small": 0.02 },
  sandbox: 0.04,
  snapshot: 0.05,
  database: { "db.t4g.micro": 0.01 },
  databaseTwoZones: { "db.t4g.micro": 0.02 },
  databaseStorage: 0.1,
  databaseStorageTwoZones: 0.2,
  disk: 0.08,
  address: 0.005,
  files: 0.02,
  trafficOut: 0.09,
  key: 1,
  secret: 0.4,
  zone: 0.5,
}

function parse(resources: object, parameters: object = {}) {
  const stack = readStack(
    JSON.stringify({ Resources: resources, Parameters: parameters }),
  )
  if (!stack) throw new Error("no stack")
  return stack
}

it("spec_awsdep_022_adds up what each resource costs, its working shown", () => {
  const stack = parse({
    GatewayInstance: {
      Type: "AWS::EC2::Instance",
      Properties: {
        InstanceType: "t3.small",
        BlockDeviceMappings: [{ Ebs: { VolumeSize: 20 } }],
      },
    },
    DataBase: {
      Type: "AWS::RDS::DBInstance",
      Properties: {
        DBInstanceClass: "db.t4g.micro",
        AllocatedStorage: "20",
        MultiAZ: true,
      },
    },
    GatewayRole: { Type: "AWS::IAM::Role" },
  })
  const read = estimate(stack, prices, { files: 10, traffic: 150, sandboxHours: 100 })
  expect(read?.unpriced).toEqual([])
  expect(read?.costs.map(({ what, how, group }) => [group, what, how])).toEqual([
    ["gateway", "Server", "730 h × $0.02"],
    ["gateway", "Disk", "20 GB × $0.08"],
    ["data", "Database", "730 h × $0.02"],
    ["data", "Storage", "20 GB × $0.2"],
    ["data", "Files in S3", "10 GB × $0.02"],
    ["network", "Traffic to the internet", "50 GB × $0.09"],
  ])
  expect(total(read?.costs ?? [])).toBeCloseTo(14.6 + 1.6 + 14.6 + 4 + 0.2 + 4.5)
})

it("spec_awsdep_022_names a size without a price instead of counting it as free", () => {
  const stack = parse({
    GatewayInstance: {
      Type: "AWS::EC2::Instance",
      Properties: { InstanceType: "constructor" },
    },
  })
  const read = estimate(stack, prices, firstUse)
  expect(read?.unpriced).toEqual(["Server"])
  expect(read?.otherSizes).toBe(true)
  expect(read?.costs.some(({ what }) => what === "Server")).toBe(false)
  expect(read && monthly(read)).toMatch(/^over \$/)
  const none = estimate(stack, { ...prices, servers: {} }, firstUse)
  expect(none?.otherSizes).toBe(false)
})

it("spec_awsdep_022_counts traffic only past the free part", () => {
  const stack = parse({ GatewayRole: { Type: "AWS::IAM::Role" } })
  const traffic = (gb: number) =>
    estimate(stack, prices, { files: 0, traffic: gb, sandboxHours: 0 })?.costs.at(-1)
  expect(traffic(100)?.amount).toBe(0)
  expect(traffic(100)?.how).toBe("within the free 100 GB")
  expect(traffic(101)?.amount).toBeCloseTo(0.09)
})

it("spec_awsdep_022_has a price for the released stack in every region it lists", () => {
  const regions = Object.keys(table.regions)
  expect(regions.length).toBeGreaterThan(30)
  const unpriced = regions.filter((region) => {
    const read = estimate(released, pricesIn(region), firstUse)
    return !read || read.unpriced.length > 0 || total(read.costs) < 20
  })
  expect(unpriced).toEqual(["ap-southeast-4", "ca-west-1", "me-central-1"])
  expect(estimate(released, pricesIn("ca-west-1"), firstUse)?.otherSizes).toBe(false)
  for (const region of ["ap-southeast-4", "me-central-1"])
    expect(estimate(released, pricesIn(region), firstUse)?.unpriced).toEqual([
      "Servers for chats",
    ])
  expect(pricesIn("constructor")).toBeUndefined()
  expect(estimate(released, undefined, firstUse)).toBeUndefined()
  expect(pricesRead).toMatch(/^\d{4}-\d{2}-\d{2}$/)
})

it("writes small amounts to the cent and larger ones without", () => {
  expect([0, 0.5, 9.994, 10.4, 1200.6].map(dollars)).toEqual([
    "$0",
    "$0.50",
    "$9.99",
    "$10",
    "$1201",
  ])
})

it("reads a typed count and keeps it in bounds", () => {
  expect(["", "12 GB", "-4", "9999999"].map(counted)).toEqual([0, 12, 4, MOST_COUNT])
})

it("spec_awsimg_008_counts the stored image and the hours of chats, only when the stack has sandboxes", () => {
  const use = { files: 0, traffic: 0, sandboxHours: 100 }
  const recipe = {
    SandboxesImage: {
      Type: "AWS::ImageBuilder::Image",
      Properties: { ImageRecipeArn: { "Fn::GetAtt": ["SandboxesImageRecipe", "Arn"] } },
    },
    SandboxesImageRecipe: {
      Type: "AWS::ImageBuilder::ImageRecipe",
      Properties: { BlockDeviceMappings: [{ Ebs: { VolumeSize: 8 } }] },
    },
  }
  const sandboxes = (stack: AwsStack, from: AwsPrices = prices) => {
    const read = estimate(stack, from, use)
    return {
      costs: read?.costs
        .filter(({ group }) => group === "sandboxes")
        .map(({ what, how }) => [what, how]),
      unpriced: read?.unpriced,
      otherSizes: read?.otherSizes,
    }
  }
  expect(sandboxes(parse(recipe))).toEqual({
    costs: [
      ["Stored image", "8 GB × $0.05"],
      ["Servers for chats", "100 h × $0.04"],
    ],
    unpriced: [],
    otherSizes: true,
  })
  expect(sandboxes(parse({ GatewayRole: { Type: "AWS::IAM::Role" } })).costs).toEqual([])
  expect(sandboxes(parse(recipe), { ...prices, sandbox: null })).toEqual({
    costs: [["Stored image", "8 GB × $0.05"]],
    unpriced: ["Servers for chats"],
    otherSizes: false,
  })
})
