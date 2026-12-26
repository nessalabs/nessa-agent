import { expect, it } from "vitest"
import {
  awsProgress,
  clock,
  rowWords,
  type AwsMade,
  type AwsMadeState,
} from "./aws-progress"
import { readStack } from "./aws-stack"

const kinds: Readonly<Record<string, string>> = {
  NetworkVpc: "AWS::EC2::VPC",
  NetworkSubnet: "AWS::EC2::Subnet",
  GatewayInstance: "AWS::EC2::Instance",
  DataFiles: "AWS::S3::Bucket",
}

const planned = Object.entries(kinds).map(([logicalId, kind]) => ({ logicalId, kind }))

const made = (
  logicalId: string,
  state: AwsMadeState,
  more: Partial<AwsMade> = {},
): AwsMade => ({
  logicalId,
  kind: kinds[logicalId] ?? "AWS::Lambda::Function",
  state,
  beganAtMs: 1_000,
  ...more,
})

const read = (
  each: readonly AwsMade[],
  more: Partial<Parameters<typeof awsProgress>[0]> = {},
) =>
  awsProgress(
    { offer: "create", undoing: false, changes: planned, made: each, ...more },
    undefined,
  )

const told = (progress: ReturnType<typeof read>) =>
  Object.fromEntries(
    progress.groups.map(({ group, state, says, done }) => [
      group.id,
      [state, says, done],
    ]),
  )

it("spec_awsdep_021_counts what is made of everything planned, by part", () => {
  const progress = read([
    made("NetworkVpc", "done", { beganAtMs: 500, endedAtMs: 4_000 }),
    made("NetworkSubnet", "working", { beganAtMs: 4_000 }),
    made("DataFiles", "done", { endedAtMs: 6_000 }),
  ])
  expect([progress.done, progress.total]).toEqual([2, 4])
  expect(progress.beganAtMs).toBe(500)
  expect(progress.undoing).toBe(false)
  expect(told(progress)).toEqual({
    gateway: ["waiting", "Waiting", 0],
    data: ["done", "Created", 1],
    network: ["working", "Creating subnet", 1],
  })
})

it("spec_awsdep_021_counts a resource AWS reports that the plan did not name", () => {
  const progress = read([made("NetworkExtra", "done")])
  expect(progress.total).toBe(5)
  expect(progress.groups.find(({ group }) => group.id === "network")?.rows).toHaveLength(
    3,
  )
})

it("spec_awsdep_021_names what failed, in AWS's words, and what AWS kept", () => {
  const progress = read(
    [
      made("NetworkVpc", "notRemoved", {
        failure: "Limit of 5 VPCs reached.",
        reason: "Not empty.",
      }),
      made("NetworkSubnet", "stopped"),
      made("DataFiles", "kept", { endedAtMs: 9_000 }),
      made("GatewayInstance", "notRemoved", { reason: "It is in use." }),
    ],
    { undoing: true },
  )
  expect(progress.failed).toEqual({
    name: "Private network",
    reason: "Limit of 5 VPCs reached.",
  })
  expect(progress.kept).toEqual(["Bucket"])
  expect(progress.notRemoved).toEqual([
    { name: "Private network", reason: "Not empty." },
    { name: "Server", reason: "It is in use." },
  ])
  expect(progress.endedAtMs).toBe(9_000)
  expect(told(progress)).toEqual({
    gateway: ["undone", "1 still there", 0],
    data: ["undone", "1 still there", 0],
    network: ["failed", "Private network failed", 0],
  })
})

it("spec_awsdep_021_shows what AWS is taking away again", () => {
  const states = [made("NetworkVpc", "undoing"), made("NetworkSubnet", "undoing")]
  expect(told(read(states, { undoing: true }))["network"]).toEqual([
    "working",
    "Removing private network and 1 more",
    0,
  ])
  expect(told(read(states, { undoing: true, offer: "update" }))["network"]?.[1]).toBe(
    "Undoing private network and 1 more",
  )
  expect(told(read([], { undoing: true }))["network"]?.[1]).toBe("Not started")
})

it("spec_awsdep_021_does not say AWS is still working once Nessa stopped looking", () => {
  const progress = read([made("NetworkVpc", "working")], { trouble: {} })
  expect(told(progress)["network"]?.[1]).toBe("Last seen creating private network")
})

it("spec_awsdep_021_says neither created nor updated when AWS does not say which", () => {
  const progress = read([made("NetworkVpc", "working"), made("DataFiles", "done")], {
    offer: undefined,
  })
  expect(told(progress)["network"]?.[1]).toBe("Changing private network")
  expect(told(progress)["data"]?.[1]).toBe("Done")
})

it("tells a row with what the file says about it when there is one", () => {
  const stack = readStack(
    JSON.stringify({
      Resources: {
        NetworkVpc: { Type: "AWS::EC2::VPC", Properties: { CidrBlock: "10.0.0.0/16" } },
      },
    }),
  )
  const progress = awsProgress({ undoing: false, changes: planned, made: [] }, stack)
  const rows = progress.groups.flatMap((group) => group.rows)
  expect(rows.find(({ id }) => id === "NetworkVpc")?.detail).toBe("10.0.0.0/16")
  expect(rows.find(({ id }) => id === "GatewayInstance")?.detail).toBe("GatewayInstance")
})

it("times a row while it is worked on, and keeps the time it took", () => {
  const row = (state: AwsMadeState | "waiting", endedAtMs?: number) => ({
    id: "a",
    name: "A",
    kind: "k",
    detail: "",
    state,
    ...(state === "waiting" ? {} : { beganAtMs: 1_000 }),
    ...(endedAtMs === undefined ? {} : { endedAtMs }),
  })
  const words = (state: AwsMadeState | "waiting", undoing = false, ended?: number) =>
    rowWords(row(state, ended), 66_000, undoing, "create")
  expect(words("working")).toBe("1:05")
  expect(words("done", false, 11_000)).toBe("0:10")
  expect(words("waiting")).toBe("Waiting")
  expect(words("waiting", true)).toBe("Not started")
  expect(
    (["failed", "stopped", "undoing", "undone", "kept", "notRemoved"] as const).map((s) =>
      words(s),
    ),
  ).toEqual(["Failed", "Stopped", "Removing", "Removed", "Kept", "Not removed"])
  expect(clock(5_000, 1_000)).toBe("0:00")
})
