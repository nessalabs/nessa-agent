import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import {
  type AwsChange,
  awsNamed,
  awsPage,
  changesByPart,
  formToSend,
  laterAnswer,
  partChangeWords,
  pointWords,
  reviewWords,
  takesAway,
  untouchedParts,
  workWords,
  profileToBegin,
  isMicrosoft,
  returnAddresses,
  signInDetails,
  signInWords,
} from "./aws-setup"
import { awsStopped, type AwsSetupView, awsMoving, awsTile } from "./aws-standing"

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
  logicalId: string,
  action: AwsChange["action"] = "add",
  replaces = false,
): AwsChange => ({ action, logicalId, replaces })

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
  expect(awsPage(view("shown", "create"))).toBe("create")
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

it("reads a change set by part, in the order the parts are told", () => {
  const parts = changesByPart([
    change("SignInPeople0A"),
    change("GatewayInstance", "modify", true),
    change("GatewayRole", "modify"),
    change("NetworkVpc"),
    change("NetworkVpcSubnet"),
    change("DataFiles", "remove"),
    change("Lambda"),
  ])
  expect(parts.map((part) => [part.name, partChangeWords(part)])).toEqual([
    ["Gateway", "1 resource changed, 1 resource replaced"],
    ["Data", "1 resource removed"],
    ["Sign-in", "1 resource added"],
    ["Network", "2 resources added"],
    ["Everything else", "1 resource added"],
  ])
  expect(changesByPart([])).toEqual([])
  expect(untouchedParts([change("GatewayRole"), change("Lambda")])).toBe(
    "Sandboxes, Data, Sign-in, Network and Audit and cost alarm",
  )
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
  expect(reviewWords(mild, false)).toContain("Nothing is deleted or replaced")
  for (const words of [
    reviewWords(mild, true),
    reviewWords([change("AWS::S3::Bucket", "remove")], true),
    reviewWords([change("AWS::EC2::VPC")], true),
  ]) {
    expect(words).not.toContain("Nothing is deleted")
    expect(words).not.toContain("This is everything")
    expect(words).toContain("more than fits here")
  }
  expect(reviewWords(mild, true)).toContain("cannot say")
})

const counts = { undoing: false, left: false }

it("spec_awsdep_021_says what AWS is doing to a new gateway and to an update", () => {
  const create = workWords(view("following", "create"), counts)
  expect(create.title).toBe("Creating Nessa in AWS")
  expect(create.says).toContain("half an hour")
  const update = workWords(view("following", "update"), counts)
  expect(update.title).toBe("Updating Nessa to 1.2.0")
  expect(update.says).not.toContain("half an hour")
  for (const step of ["protecting", "verifying"] as const) {
    expect(workWords(view(step, "create"), counts).says).toBe(
      "AWS is done. Waiting for the gateway to answer.",
    )
    expect(workWords(view(step), counts)).toEqual({
      title: "Checking Nessa",
      says: "Waiting for the gateway to answer.",
    })
  }
  expect(workWords(view("following"), counts).title).toBe("AWS is changing Nessa")
})

it("spec_awsdep_021_says that AWS is undoing it, and only then that it has", () => {
  const undoing = { ...counts, undoing: true }
  expect(workWords(view("following", "create"), undoing)).toEqual({
    title: "Nessa wasn’t created",
    says: "AWS is removing what it had made.",
  })
  expect(workWords(view("undone", "create"), undoing).says).toBe(
    "AWS removed what it had made.",
  )
  expect(
    workWords(view("undone", "create"), { undoing: true, left: true }).says,
  ).toContain("except")
  expect(workWords(view("undone"), undoing).title).toBe("The change didn’t finish")
  expect(workWords(view("following", "update"), undoing).says).toBe(
    "AWS is putting everything back as it was.",
  )
  expect(workWords(view("undone", "update"), undoing)).toEqual({
    title: "The update didn’t finish",
    says: "AWS put everything back as it was.",
  })
})

it("says that a stopped setup stopped, before anything else", () => {
  const stopped = { ...view("following", "create"), trouble: { message: "no" } }
  expect(workWords(stopped, { ...counts, undoing: true }).title).toBe("The setup stopped")
})

it("sends a form only once its needed fields are filled, trimmed", () => {
  const sizes = { gateway: "t3.small", database: "db.t4g.micro", twoZones: false }
  const filled = {
    gatewayAddress: " Team.Example.com ",
    adminEmail: " a@b.co ",
    signsIn: "aws",
    issuer: " https://id.example.com ",
    clientId: " nessa ",
    enterpriseName: " ",
  } as const
  expect(formToSend({ ...filled, gatewayAddress: " " }, sizes)).toBeUndefined()
  expect(formToSend({ ...filled, adminEmail: "" }, sizes)).toBeUndefined()
  expect(formToSend(filled, undefined)).toBeUndefined()
  expect(formToSend(filled, sizes)).toEqual({
    gatewayAddress: "team.example.com",
    adminEmail: "a@b.co",
    sizes,
  })
  const company = { ...filled, signsIn: "company" } as const
  expect(formToSend(company, sizes)).toEqual({
    gatewayAddress: "team.example.com",
    adminEmail: "a@b.co",
    sizes,
    signIn: { issuer: "https://id.example.com", clientId: "nessa" },
  })
  const enterpriseName = " Acme Group "
  expect(formToSend({ ...company, enterpriseName }, sizes)?.signIn).toEqual({
    issuer: "https://id.example.com",
    clientId: "nessa",
    enterpriseName: "Acme Group",
  })
  expect(formToSend({ ...filled, enterpriseName }, sizes)).not.toHaveProperty("signIn")
  expect(formToSend({ ...company, issuer: " " }, sizes)).toBeUndefined()
  expect(formToSend({ ...company, clientId: "" }, sizes)).toBeUndefined()
})

it("spec_awsdep_023_asks a company to register the addresses the stack registers itself", () => {
  const released = JSON.parse(
    readFileSync("deploy/aws/cdk/template/nessa.template.json", "utf8"),
  )
  const client = Object.values<{ Type: string; Properties: Record<string, unknown> }>(
    released.Resources,
  ).find(({ Type }) => Type === "AWS::Cognito::UserPoolClient")
  const urls = client?.Properties.CallbackURLs as readonly (
    string | { readonly "Fn::Join": readonly [string, readonly unknown[]] }
  )[]
  const written = urls.map((url) =>
    typeof url === "string"
      ? url
      : url["Fn::Join"][1]
          .map((part) => (typeof part === "string" ? part : "team.example.com"))
          .join(""),
  )
  expect(returnAddresses(" Team.example.com")).toEqual(written)
  expect(returnAddresses(" ")).toEqual([])
})

it("spec_awsdep_023_names the sign-in a stack uses, and only what it knows of it", () => {
  expect(isMicrosoft("https://login.microsoftonline.com/9f/v2.0")).toBe(true)
  expect(isMicrosoft("https://login.microsoftonline.com.example.net/")).toBe(false)
  expect(isMicrosoft("https://company.okta.com")).toBe(false)
  expect(signInWords(undefined)).toBe("Accounts in your AWS")
  expect(signInWords("https://login.microsoftonline.com/9f/v2.0")).toBe("Microsoft")
  expect(signInWords("https://company.okta.com/")).toBe("company.okta.com")
  expect(signInDetails(undefined).how).toBe("Invite only")
  expect(signInDetails({}).first).toContain("password AWS emailed you")
  const own = signInDetails({ issuer: "https://company.okta.com" })
  expect(own.how).toBe("company.okta.com · invite only")
  expect(own.first).toContain("company account")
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

it("begins with a typed profile only when the list was cut short", () => {
  const profiles = [
    { name: "default", region: "us-east-1", kind: "keys" as const },
    { name: "sandbox", kind: "assumedRole" as const },
  ]
  const whole = { items: profiles, truncated: false }
  const start = { items: profiles, truncated: true }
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
  expect(profileToBegin({ items: [], truncated: true }, undefined, "zebra")).toEqual({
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
