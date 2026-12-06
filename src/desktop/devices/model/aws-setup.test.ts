import { expect, it } from "vitest"
import {
  awsStopped,
  type AwsChange,
  type AwsSetupView,
  awsMoving,
  awsNamed,
  awsTile,
  awsPage,
  changesByPart,
  formToSend,
  laterAnswer,
  partChangeWords,
  partOf,
  pointWords,
  profileDetail,
  reviewWords,
  takesAway,
  workRows,
  profileToBegin,
} from "./aws-setup"

const steps = [
  "looking",
  "foreign",
  "offering",
  "planning",
  "shown",
  "executing",
  "following",
  "protecting",
  "verifying",
  "removable",
  "removing",
  "ready",
  "undone",
  "notServing",
] as const

function view(step: AwsSetupView["step"], offer?: AwsSetupView["offer"]): AwsSetupView {
  return {
    release: "1.2.0",
    step,
    ...(offer ? { offer } : {}),
  }
}

const change = (
  kind: string,
  action: AwsChange["action"] = "add",
  replaces = false,
): AwsChange => ({ action, kind, replaces })

it("gives every step of every offer one page, and no setup the profile list", () => {
  expect(awsPage(undefined)).toBe("profiles")
  const pages = steps.flatMap((step) =>
    ([undefined, "create", "update"] as const).map((offer) => awsPage(view(step, offer))),
  )
  expect(pages.every((page) => typeof page === "string" && page !== "profiles")).toBe(
    true,
  )
  expect(awsPage(view("offering", "create"))).toBe("create")
  expect(awsPage(view("planning", "create"))).toBe("create")
  expect(awsPage(view("offering", "update"))).toBe("update")
  expect(awsPage(view("planning", "update"))).toBe("update")
  expect(awsPage(view("shown", "update"))).toBe("review")
  for (const step of ["executing", "following", "protecting", "verifying"] as const)
    expect(awsPage(view(step))).toBe("working")
  expect(awsPage(view("notServing"))).toBe("not-serving")
})

it("reads a setup again only while the gateway is still working on it", () => {
  expect(awsMoving(undefined)).toBe(false)
  const moving = steps.filter((step) => awsMoving(view(step)))
  expect(moving).toEqual([
    "looking",
    "planning",
    "executing",
    "following",
    "protecting",
    "verifying",
    "removing",
  ])
})

it("keeps the later of two answers by the order they were asked in", () => {
  expect(laterAnswer(0, 1)).toBe(true)
  expect(laterAnswer(2, 2)).toBe(false)
  expect(laterAnswer(3, 2)).toBe(false)
})

it("puts every resource type of the stack in a part", () => {
  const parts: Record<string, string> = {
    "AWS::EC2::VPC": "network",
    "AWS::EC2::Subnet": "network",
    "AWS::EC2::SecurityGroup": "network",
    "AWS::Route53::RecordSet": "network",
    "AWS::EC2::Instance": "gateway",
    "AWS::IAM::Role": "gateway",
    "AWS::RDS::DBInstance": "database",
    "AWS::SecretsManager::Secret": "database",
    "AWS::S3::Bucket": "files",
    "AWS::KMS::Key": "keys",
    "AWS::EC2::LaunchTemplate": "sandboxes",
    "AWS::Cognito::UserPool": "sign-in",
    "AWS::CloudTrail::Trail": "audit",
    "AWS::Budgets::Budget": "audit",
    "AWS::Lambda::Function": "other",
  }
  for (const [kind, part] of Object.entries(parts)) expect(partOf(kind)).toBe(part)
})

it("reads a change set by part, in the order the parts are told", () => {
  const parts = changesByPart([
    change("AWS::Cognito::UserPool"),
    change("AWS::EC2::Instance", "modify", true),
    change("AWS::IAM::Role", "modify"),
    change("AWS::EC2::VPC"),
    change("AWS::EC2::Subnet"),
    change("AWS::S3::Bucket", "remove"),
    change("AWS::Lambda::Function"),
  ])
  expect(parts.map((part) => [part.name, partChangeWords(part)])).toEqual([
    ["Network", "2 resources added"],
    ["Gateway", "1 resource changed, 1 resource replaced"],
    ["Files", "1 resource removed"],
    ["Sign-in", "1 resource added"],
    ["Everything else", "1 resource added"],
  ])
  expect(changesByPart([])).toEqual([])
})

it("says when a change set deletes or replaces something", () => {
  expect(takesAway([change("AWS::IAM::Role", "modify")], false)).toBe("no")
  expect(takesAway([change("AWS::IAM::Role", "modify", true)], false)).toBe("yes")
  expect(takesAway([change("AWS::S3::Bucket", "remove")], false)).toBe("yes")
})

it("does not call a list that was cut short safe", () => {
  const mild = [change("AWS::IAM::Role", "modify")]
  expect(takesAway(mild, true)).toBe("unknown")
  expect(takesAway([change("AWS::S3::Bucket", "remove")], true)).toBe("yes")
  expect(reviewWords("update", mild, false)).toContain("Nothing is deleted or replaced")
  for (const words of [
    reviewWords("update", mild, true),
    reviewWords("update", [change("AWS::S3::Bucket", "remove")], true),
    reviewWords("create", [change("AWS::EC2::VPC")], true),
  ]) {
    expect(words).not.toContain("Nothing is deleted")
    expect(words).not.toContain("This is everything")
    expect(words).toContain("more than fits here")
  }
  expect(reviewWords("update", mild, true)).toContain("cannot say")
})

it("files a resource kind it does not know, or one named like a built-in, under everything else", () => {
  for (const kind of [
    "constructor",
    "toString",
    "__proto__",
    "AWS::constructor::X",
    "hasOwnProperty::valueOf",
  ])
    expect(partOf(kind)).toBe("other")
  expect(changesByPart([change("constructor")]).map((part) => part.id)).toEqual(["other"])
  expect(
    profileDetail({ name: "a", kind: "constructor" as never, region: "us-west-2" }),
  ).toBe("us-west-2 · another way of signing in")
})

it("shows the step being worked on, the ones done and the ones waiting", () => {
  const states = (step: AwsSetupView["step"]) =>
    workRows(view(step)).map((row) => row.state)
  expect(states("executing")).toEqual(["working", "waiting", "waiting"])
  expect(states("following")).toEqual(["working", "waiting", "waiting"])
  expect(states("protecting")).toEqual(["done", "working", "waiting"])
  expect(states("verifying")).toEqual(["done", "done", "working"])
  expect(workRows(view("verifying"))[2]?.detail).toContain("1.2.0")
})

it("says a profile's region and how it signs in", () => {
  expect(profileDetail({ name: "a", region: "us-west-2", kind: "singleSignOn" })).toBe(
    "us-west-2 · signs in with SSO",
  )
  expect(profileDetail({ name: "a", kind: "keys" })).toBe("No region set · access keys")
})

it("sends a form only once its needed fields are filled, trimmed", () => {
  expect(formToSend({ gatewayAddress: " ", adminEmail: "a@b.co" })).toBeUndefined()
  expect(
    formToSend({ gatewayAddress: "team.example.com", adminEmail: "" }),
  ).toBeUndefined()
  expect(
    formToSend({ gatewayAddress: " Team.Example.com ", adminEmail: " a@b.co " }),
  ).toEqual({ gatewayAddress: "team.example.com", adminEmail: "a@b.co" })
})

it("says where to point the name only when the stack made no record", () => {
  const team = { origin: "https://team.example.com", pointAt: "203.0.113.10" }
  for (const when of ["waiting", "unanswered"] as const) {
    expect(pointWords({ origin: team.origin, recorded: false }, when)).toBeUndefined()
    expect(pointWords({}, when)).toBeUndefined()
    expect(pointWords({ ...team, recorded: false }, when)).toBe(
      "Nessa made no DNS record for team.example.com. Point it at 203.0.113.10 where you keep its DNS.",
    )
  }
  expect(pointWords({ pointAt: "203.0.113.10" }, "waiting")).toContain(
    "the gateway’s name",
  )
  expect(pointWords({ ...team, recorded: true }, "waiting")).toBeUndefined()
  expect(pointWords({ ...team, recorded: true }, "unanswered")).toBe(
    "Nessa added a record for team.example.com in Route 53. If its DNS is kept somewhere else, point it at 203.0.113.10 there.",
  )
})

it("asks where the gateway answers only once the stack has settled", () => {
  const named = steps.filter((step) => awsNamed(view(step)))
  expect(named).toEqual(["protecting", "verifying", "ready", "notServing"])
  expect(awsNamed(view("offering", "update"))).toBe(true)
  expect(awsNamed(view("planning", "update"))).toBe(true)
  expect(awsNamed(view("offering", "create"))).toBe(false)
})

it("reads a working step that says what went wrong as stopped, not moving", () => {
  for (const step of steps) {
    const troubled = { ...view(step), trouble: { message: "AWS said no." } }
    expect(awsMoving(troubled)).toBe(false)
    expect(awsStopped(troubled)).toBe(awsMoving(view(step)))
    expect(awsStopped(view(step))).toBe(false)
  }
})

it("says where a stopped setup stopped, on the row it was working on", () => {
  const rows = workRows({ ...view("following"), trouble: { message: "no" } })
  expect(rows.map((row) => row.detail)).toEqual([
    "Nessa stopped while AWS was applying the changes.",
    "Deleting the stack by accident is turned off.",
    "Waiting for the gateway to answer on Nessa 1.2.0.",
  ])
})

it("begins with a typed profile only when the list was cut short", () => {
  const profiles = [
    { name: "default", region: "us-east-1", kind: "keys" as const },
    { name: "sandbox", kind: "assumedRole" as const },
  ]
  const whole = { profiles, whole: true }
  const start = { profiles, whole: false }
  expect(profileToBegin(whole, "default", "zebra")).toEqual({
    name: "default",
    listed: profiles[0],
  })
  expect(profileToBegin(whole, "gone", "")).toBeUndefined()
  expect(profileToBegin(whole, undefined, "zebra")).toBeUndefined()
  expect(profileToBegin(start, "default", " zebra ")).toEqual({ name: "zebra" })
  expect(profileToBegin(start, "default", "sandbox")).toEqual({
    name: "sandbox",
    listed: profiles[1],
  })
  expect(profileToBegin(start, "default", "  ")).toEqual({
    name: "default",
    listed: profiles[0],
  })
  expect(profileToBegin({ profiles: [], whole: false }, undefined, "zebra")).toEqual({
    name: "zebra",
  })
})

it("reads an open setup as one tile on the Devices list", () => {
  const tile = (step: AwsSetupView["step"], trouble?: { message: string }) =>
    awsTile({
      ...view(step),
      profile: "team-admin",
      region: "us-west-2",
      ...(trouble ? { trouble } : {}),
    })
  expect(tile("following")).toEqual({
    said: "Setting up",
    status: "online",
    kind: "team-admin · us-west-2",
  })
  expect(tile("removing").said).toBe("Removing")
  expect(tile("following", { message: "AWS said no." })).toMatchObject({
    said: "Stopped",
    status: "offline",
  })
  expect(tile("ready")).toMatchObject({ said: "Ready", status: "ready" })
  expect(tile("notServing")).toMatchObject({ said: "Not answering", status: "offline" })
  for (const step of ["foreign", "offering", "shown", "undone", "removable"] as const)
    expect(tile(step)).toMatchObject({ said: "Waiting for you", status: "offline" })
  for (const step of steps) expect(tile(step).said).not.toBe("")
})
