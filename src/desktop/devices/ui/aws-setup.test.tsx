// @vitest-environment jsdom
import {
  AwsSetupErrorCode,
  type AwsMade,
  type AwsProfile,
  type AwsSetupSizes,
  type AwsSetupView,
  type AwsSignInView,
} from "@nessa/client/internal"
import { readFileSync } from "node:fs"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClipboardProvider } from "../../../conversation"
import { ClockProvider } from "../../../clock"
import { saveFile } from "../../../host"
import type { AwsAnswer, AwsSetupGateway } from "../adapters/aws-setup-gateway"
import { AwsSetup } from "./aws-setup"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

vi.mock("../../../host", async (original) => ({
  ...(await original<typeof import("../../../host")>()),
  saveFile: vi.fn(async () => {}),
}))

const released = JSON.parse(
  readFileSync("deploy/aws/cdk/template/nessa.template.json", "utf8"),
)

function stackWith(sizes: AwsSetupSizes | undefined): string {
  if (sizes) {
    released.Parameters.GatewayInstanceType.Default = sizes.gateway
    released.Parameters.DatabaseInstanceClass.Default = sizes.database
    released.Parameters.DatabaseMultiAz.Default = String(sizes.twoZones)
  }
  return JSON.stringify(released)
}

const small: AwsSetupSizes = {
  gateway: "t3.small",
  database: "db.t4g.micro",
  twoZones: false,
}
const form = {
  gatewayAddress: "team.example.com",
  adminEmail: "admin@example.com",
  sizes: small,
}
const adds = [
  { action: "add", logicalId: "NetworkVpc", kind: "AWS::EC2::VPC", replaces: false },
  {
    action: "add",
    logicalId: "SignInPeople",
    kind: "AWS::Cognito::UserPool",
    replaces: false,
  },
] as const

const made = (
  logicalId: string,
  state: AwsMade["state"],
  more: Partial<AwsMade> = {},
): AwsMade => ({
  logicalId,
  kind: adds.find((each) => each.logicalId === logicalId)?.kind ?? "AWS::S3::Bucket",
  state,
  beganAtMs: 1_000,
  ...more,
})

let root: Root
let container: HTMLDivElement
beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})
afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

const profiles: AwsProfile[] = [
  { name: "default", region: "us-west-2", kind: "singleSignOn" },
  { name: "bare", kind: "keys" },
]

const regions = [
  { id: "us-east-1", name: "N. Virginia" },
  { id: "us-west-2", name: "Oregon" },
]

function view(
  step: AwsSetupView["step"],
  more: Partial<AwsSetupView> = {},
): AwsSetupView {
  return {
    setup: 1,
    run: 1,
    profile: "default",
    region: "us-west-2",
    release: "1.2.0",
    step,
    changes: [],
    made: [],
    undoing: false,
    truncated: false,
    ...more,
  }
}

const ok = <T,>(value: T): AwsAnswer<T> => ({ ok: true, value })

function gatewayAt(open: AwsSetupView | undefined) {
  const state: { open: AwsSetupView | undefined; signIn: AwsSignInView | undefined } = {
    open,
    signIn: undefined,
  }
  const asked: string[] = []
  const files: string[] = []
  const answer = (name: string, next: () => AwsSetupView) => async () => {
    asked.push(name)
    state.open = next()
    return ok(state.open)
  }
  const gateway: AwsSetupGateway = {
    pollMs: 15,
    signIn: {
      timeZone: "America/Vancouver",
      pollMs: 15,
      openingPollMs: 15,
      read: async () => ok(state.signIn),
      begin: async (region, startUrl) => {
        asked.push(`sign in ${region} ${startUrl ?? ""}`.trim())
        state.signIn = { attempt: (state.signIn?.attempt ?? 0) + 1, step: "opening" }
        return ok(state.signIn)
      },
      renew: async (profile) => {
        asked.push(`renew ${profile}`)
        state.signIn = { attempt: (state.signIn?.attempt ?? 0) + 1, step: "opening" }
        return ok(state.signIn)
      },
      choose: async (seen, account, role) => {
        asked.push(`choose ${account} ${role ?? ""}`.trim())
        state.signIn = { attempt: seen.attempt, step: "finishing" }
        return ok(state.signIn)
      },
      cancel: async (seen) => {
        asked.push("cancel")
        state.signIn = { attempt: seen.attempt, step: "failed", cause: "cancelled" }
        return ok(state.signIn)
      },
      open: (url) => asked.push(`open ${url}`),
    },
    profiles: async () => ok({ items: profiles, truncated: false, regions }),
    read: async () => ok(state.open),
    begin: async (profile, region) => {
      asked.push(`begin ${profile} ${region ?? ""}`.trim())
      state.open = view("looking", { profile, region: region ?? "us-west-2" })
      return ok(state.open)
    },
    template: async (sizes) => {
      const picked = sizes ?? small
      files.push(picked.gateway)
      return ok(stackWith(picked))
    },
    plan: async (seen, form) => {
      asked.push(`plan ${JSON.stringify(form ?? null)}`)
      state.open = { ...seen, step: "planning" }
      return ok(state.open)
    },
    back: answer("back", () => view("offering", { offer: "create", run: 2 })),
    approve: answer("approve", () => view("executing", { offer: state.open?.offer })),
    remove: answer("remove", () => view("removing")),
    again: answer("again", () => view("looking", { run: 2 })),
    served: async () =>
      ok({ origin: "https://team.example.com", pointAt: "203.0.113.10", recorded: true }),
    close: async () => {
      asked.push("close")
      state.open = undefined
      return ok(undefined)
    },
  }
  return { gateway, state, asked, files }
}

async function settle(ms = 30) {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, ms))
  })
}

const written: string[] = []

async function show(gateway: AwsSetupGateway, onConnect = vi.fn()) {
  await act(async () => {
    root.render(
      <ClockProvider now={() => 61_000} elapsed={() => 0}>
        <ClipboardProvider write={async (text) => void written.push(text)}>
          <AwsSetup gateway={gateway} onBack={() => {}} onConnect={onConnect} />
        </ClipboardProvider>
      </ClockProvider>,
    )
  })
  await settle()
  return onConnect
}

const page = () =>
  container.querySelector("[data-aws-page]")?.getAttribute("data-aws-page")

async function press(action: string) {
  const button = document.querySelector<HTMLButtonElement>(
    `[data-aws-action="${action}"]`,
  )
  if (!button) throw new Error(`no ${action}`)
  await act(async () => button.click())
  await settle()
}

async function pick(kind: "profile" | "account" | "role", id: string) {
  const row = container.querySelector<HTMLButtonElement>(`[data-aws-${kind}="${id}"]`)
  if (!row) throw new Error(`no ${kind} ${id}`)
  await act(async () => row.click())
  await settle()
}

async function type(field: string, text: string) {
  const input = container.querySelector<HTMLInputElement>(`[data-aws-field="${field}"]`)
  if (!input) throw new Error(`no ${field}`)
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  await act(async () => {
    set?.call(input, text)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

it("walks a first setup from the profile to a ready gateway", async () => {
  const { gateway, state, asked } = gatewayAt(undefined)
  const onConnect = await show(gateway)
  expect(page()).toBe("profiles")
  expect(container.querySelector('[data-aws-profile="default"]')?.textContent).toContain(
    "Company sign-in · Oregon",
  )

  await pick("profile", "default")
  expect(asked).toEqual(["begin default"])
  expect(page()).toBe("looking")

  state.open = view("offering", { offer: "create" })
  await settle()
  expect(page()).toBe("create")
  expect(textOf("[data-aws-total]")).toMatch(/^\$\d+$/)
  expect(textOf("[data-aws-pill]")).toContain(textOf("[data-aws-total]"))

  await press("plan")
  expect(document.activeElement?.getAttribute("data-aws-field")).toBe("gateway-address")
  await type("gateway-address", "team.example.com")
  await press("plan")
  expect(document.activeElement?.getAttribute("data-aws-field")).toBe("admin-email")
  await type("admin-email", "admin@example.com")
  expect(asked.some((each) => each.startsWith("plan"))).toBe(false)
  await press("plan")
  expect(asked.at(-1)).toBe(`plan ${JSON.stringify(form)}`)
  expect(confirming()).toBeNull()

  state.open = view("shown", { offer: "create", changes: [...adds], form })
  await settle()
  expect(page()).toBe("create")
  expect(confirming()?.textContent).toContain("Oregon")
  expect(confirming()?.textContent).toContain("t3.small")

  await press("approve")
  expect(page()).toBe("working")
  expect(confirming()).toBeNull()
  state.open = view("following", {
    offer: "create",
    changes: [...adds],
    made: [
      made("NetworkVpc", "done", { endedAtMs: 31_000 }),
      made("SignInPeople", "working"),
    ],
  })
  await settle()
  expect(textOf("[data-aws-made]")).toBe("1")
  expect(
    [...container.querySelectorAll("[data-aws-work-row]")].map((row) => [
      row.getAttribute("data-aws-work-row"),
      row.getAttribute("data-state"),
    ]),
  ).toEqual([
    ["sign-in", "working"],
    ["network", "done"],
  ])
  await click('[data-aws-work-row="sign-in"]')
  expect(textOf('[data-aws-made-row="SignInPeople"]')).toContain("1:00")

  state.open = view("ready")
  await settle()
  expect(page()).toBe("ready")
  expect(container.querySelector("[data-aws-address]")?.textContent).toBe(
    "team.example.com",
  )
  await press("connect")
  expect(onConnect).toHaveBeenCalledWith("team.example.com")
})

const textOf = (selector: string) => container.querySelector(selector)?.textContent ?? ""
const confirming = () => document.querySelector("[data-aws-confirm]")

async function click(selector: string) {
  const button = document.querySelector<HTMLElement>(selector)
  if (!button) throw new Error(`no ${selector}`)
  await act(async () => button.click())
  await settle()
}

async function choose(field: string, label: string) {
  const menu = container.querySelector<HTMLElement>(`[data-aws-field="${field}"]`)
  if (!menu) throw new Error(`no ${field}`)
  await act(async () => {
    menu.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  const option = [
    ...document.querySelectorAll<HTMLElement>('[role^="menuitem"], [role="option"]'),
  ].find((each) => each.textContent?.includes(label))
  if (!option) throw new Error(`no ${label}`)
  await act(async () => option.click())
  await settle()
}

const offering = () => view("offering", { offer: "create" })
const disabledField = (field: string) =>
  container.querySelector<HTMLButtonElement>(`[data-aws-field="${field}"]`)?.disabled

it("spec_awsdep_020_plans with exactly the sizes the file on screen was written with", async () => {
  const { gateway, state, asked } = gatewayAt(offering())
  await show(gateway)
  await type("gateway-address", "team.example.com")
  await type("admin-email", "admin@example.com")
  const before = textOf("[data-aws-total]")
  const template = gateway.template
  let release = () => {}
  gateway.template = async (sizes) => {
    await new Promise<void>((resolve) => {
      release = resolve
    })
    return template(sizes)
  }
  await choose("gateway-size", "t3.large")
  expect(disabled("plan")).toBe(true)
  expect(disabled("save-stack")).toBe(true)
  await act(async () => release())
  await settle()
  expect(disabled("plan")).toBe(false)
  expect(textOf("[data-aws-total]")).not.toBe(before)
  await press("save-stack")
  const saved = vi.mocked(saveFile).mock.lastCall?.[0]
  const text = await new Promise<string>((resolve) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.readAsText(saved as Blob)
  })
  expect(JSON.parse(text).Parameters.GatewayInstanceType.Default).toBe("t3.large")
  await press("plan")
  expect(asked.at(-1)).toContain('"gateway":"t3.large"')
  state.open = view("shown", {
    offer: "create",
    changes: [...adds],
    form: { ...form, sizes: { ...small, gateway: "t3.large" } },
  })
  await settle()
  await click('[data-aws-confirm] [data-aws-action="back"]')
  expect(asked.at(-1)).toBe("back")
  expect(page()).toBe("create")
  expect(confirming()).toBeNull()
  expect(
    container.querySelector<HTMLInputElement>('[data-aws-field="gateway-address"]')
      ?.value,
  ).toBe("team.example.com")
  expect(textOf('[data-aws-field="gateway-size"]')).toContain("t3.large")
})

it("spec_awsdep_023_sets up with the company's own sign-in", async () => {
  const { gateway, state, asked, files } = gatewayAt(offering())
  gateway.served = async () =>
    ok({
      origin: "https://team.example.com",
      recorded: true,
      issuer: "https://company.okta.com",
    })
  await show(gateway)
  expect(has('[data-aws-field="issuer"]')).toBe(false)
  expect(has('[data-aws-group="sign-in"]')).toBe(true)
  const read = files.length
  await choose("signs-in", "Your company’s sign-in")
  expect(files.length).toBe(read)
  expect(has('[data-aws-group="sign-in"]')).toBe(false)
  expect(textOf("[data-aws-returns]")).not.toContain("https://")
  await type("gateway-address", "team.example.com")
  await type("admin-email", "admin@example.com")
  expect(textOf("[data-aws-returns]")).toContain(
    "https://team.example.com/hosted-return.html",
  )
  expect(container.textContent).toContain("fill in its IdentityIssuer")
  await click('[aria-label="Copy https://team.example.com/?gateway"]')
  expect(written.at(-1)).toBe("https://team.example.com/?gateway")
  expect(has("[data-aws-microsoft]")).toBe(false)

  await press("plan")
  expect(document.activeElement?.getAttribute("data-aws-field")).toBe("issuer")
  await type("issuer", "https://login.microsoftonline.com/9f1c/v2.0")
  expect(has("[data-aws-microsoft]")).toBe(true)
  await type("issuer", "https://company.okta.com")
  await press("plan")
  expect(document.activeElement?.getAttribute("data-aws-field")).toBe("client-id")
  expect(asked.some((each) => each.startsWith("plan"))).toBe(false)
  await type("client-id", "nessa")
  await type("enterprise-name", "Acme Group")
  await press("plan")
  const signIn = {
    issuer: "https://company.okta.com",
    clientId: "nessa",
    enterpriseName: "Acme Group",
  }
  expect(asked.at(-1)).toBe(`plan ${JSON.stringify({ ...form, signIn })}`)

  state.open = view("shown", {
    offer: "create",
    changes: [...adds],
    form: { ...form, signIn },
  })
  await settle()
  expect(confirming()?.textContent).toContain("company.okta.com")
  expect(confirming()?.textContent).toContain("Acme Group")
  state.open = view("ready")
  await click('[data-aws-confirm] [data-aws-action="approve"]')
  state.open = view("ready")
  await settle()
  expect(container.textContent).toContain("company.okta.com · invite only")
  expect(container.textContent).toContain("Sign in with your company account")
})

it("spec_awsdep_025_sets up with the company's own sign-in and no enterprise", async () => {
  const { gateway, asked } = gatewayAt(offering())
  await show(gateway)
  await choose("signs-in", "Your company’s sign-in")
  await type("gateway-address", "team.example.com")
  await type("admin-email", "admin@example.com")
  await type("issuer", "https://company.okta.com")
  await type("client-id", "nessa")
  await press("plan")
  const signIn = { issuer: "https://company.okta.com", clientId: "nessa" }
  expect(asked.at(-1)).toBe(`plan ${JSON.stringify({ ...form, signIn })}`)
})

it("spec_awsdep_020_opens a part and shows what the file says about a resource", async () => {
  const { gateway } = gatewayAt(offering())
  await show(gateway)
  await click('[data-aws-group="data"]')
  const database = [...container.querySelectorAll("[data-aws-resource]")].find((row) =>
    row.textContent?.includes("Postgres database"),
  )
  const id = database?.getAttribute("data-aws-resource")
  await click(`[data-aws-resource="${id}"]`)
  const properties = textOf(`[data-aws-properties="${id}"]`)
  expect(properties).toContain("AWS::RDS::DBInstance")
  expect(properties).toContain("StorageEncrypted")
})

it("spec_awsdep_020_says when the file could not be read, and creates nothing from it", async () => {
  const { gateway } = gatewayAt(offering())
  const template = gateway.template
  gateway.template = async () => ok("not a stack")
  await show(gateway)
  expect(has("[data-aws-stack-unread]")).toBe(true)
  expect(has("[data-aws-total]")).toBe(false)
  expect(disabled("plan")).toBe(true)
  gateway.template = template
  await press("read-stack")
  expect(has("[data-aws-stack-unread]")).toBe(false)
  expect(disabled("plan")).toBe(false)
})

it("says when the file could not be saved", async () => {
  const { gateway } = gatewayAt(offering())
  await show(gateway)
  vi.mocked(saveFile).mockRejectedValueOnce(new Error("full"))
  await press("save-stack")
  expect(textOf("[data-aws-message]")).toBe("Nessa could not save the file.")
})

it("spec_awsdep_022_changes the estimate with the use, and never the file", async () => {
  const { gateway, files } = gatewayAt(offering())
  await show(gateway)
  const before = textOf("[data-aws-total]")
  const reads = files.length
  await type("traffic", "5000")
  expect(textOf("[data-aws-total]")).not.toBe(before)
  expect(files).toHaveLength(reads)
  await click(".aws-star")
  expect(textOf(".aws-cost-note")).toContain("public price list")
})

it("spec_awsdep_022_says when it has no prices for a region, and still creates", async () => {
  const { gateway } = gatewayAt(
    view("offering", { offer: "create", region: "us-gov-west-1" }),
  )
  await show(gateway)
  expect(has("[data-aws-no-prices]")).toBe(true)
  expect(has("[data-aws-total]")).toBe(false)
  expect(textOf("[data-aws-pill]")).not.toContain("$")
  expect(disabled("plan")).toBe(false)
})

it("spec_awsdep_020_moves to another region and keeps the page and what was typed", async () => {
  const { gateway, state, asked } = gatewayAt(offering())
  await show(gateway)
  await type("gateway-address", "team.example.com")
  await choose("region", "N. Virginia")
  expect(asked.at(-1)).toBe("begin default us-east-1")
  expect(page()).toBe("create")
  expect(disabled("plan")).toBe(true)
  expect(disabledField("gateway-size")).toBe(true)
  state.open = view("offering", { offer: "create", region: "us-east-1", run: 2 })
  await settle()
  expect(disabled("plan")).toBe(false)
  expect(
    container.querySelector<HTMLInputElement>('[data-aws-field="gateway-address"]')
      ?.value,
  ).toBe("team.example.com")
})

it("shows what another region holds when it is no fresh start", async () => {
  const { gateway, state } = gatewayAt(offering())
  await show(gateway)
  await choose("region", "N. Virginia")
  state.open = view("foreign", { region: "us-east-1", run: 2 })
  await settle()
  expect(page()).toBe("foreign")
})

it("spec_awsdep_021_says why a first setup failed and starts over with what was typed", async () => {
  const { gateway, state, asked } = gatewayAt(
    view("undone", {
      offer: "create",
      form,
      changes: [...adds],
      made: [
        made("NetworkVpc", "failed", { failure: "Limit of 5 VPCs reached." }),
        made("DataFiles", "kept"),
      ],
      trouble: { code: "aws_stack_stuck", message: "Limit of 5 VPCs reached." },
    }),
  )
  await show(gateway)
  expect(page()).toBe("undone")
  expect(textOf("[data-aws-why]")).toContain("Limit of 5 VPCs reached.")
  expect(textOf("[data-aws-kept]")).toContain("bucket")
  expect(has("[data-aws-trouble]")).toBe(false)
  gateway.remove = async () => {
    asked.push("remove")
    state.open = view("removing", { run: 2 })
    return ok(state.open)
  }
  await press("start-over")
  expect(page()).toBe("create")
  state.open = view("removable", { run: 2 })
  await settle()
  await settle()
  expect(asked).toEqual(["again", "remove"])
  expect(page()).toBe("create")
  state.open = view("offering", { offer: "create", run: 3 })
  await settle()
  expect(disabled("plan")).toBe(false)
  expect(
    container.querySelector<HTMLInputElement>('[data-aws-field="gateway-address"]')
      ?.value,
  ).toBe("team.example.com")
})

it("spec_awsdep_021_tells an update AWS took back as an update, with nothing to start over", async () => {
  const { gateway, files } = gatewayAt(
    view("undone", {
      offer: "update",
      undoing: true,
      changes: [{ ...adds[0], action: "modify" }],
      made: [made("NetworkVpc", "failed", { failure: "Not allowed." })],
    }),
  )
  await show(gateway)
  expect(textOf(".devices-heading")).toContain("The update didn’t finish")
  expect(container.textContent).not.toContain("created")
  expect(has('[data-aws-action="start-over"]')).toBe(false)
  expect(has('[data-aws-action="again"]')).toBe(true)
  expect(files).toEqual([])
})

it("spec_awsdep_021_asks once to remove what a failed setup left, and shows why it was refused", async () => {
  const { gateway, asked } = gatewayAt(view("undone", { offer: "create", form }))
  await show(gateway)
  gateway.again = async () => {
    asked.push("again")
    return ok(view("removable", { run: 2 }))
  }
  gateway.read = async () => ok(view("removable", { run: 2 }))
  gateway.remove = async () => {
    asked.push("remove")
    return { ok: false, refusal: AwsSetupErrorCode.AwsUnavailable }
  }
  await press("start-over")
  await settle(80)
  expect(asked).toEqual(["again", "remove"])
  expect(page()).toBe("removable")
  expect(textOf("[data-aws-message]")).not.toBe("")
})

it("spec_awsdep_021_asks once to remove a stack that is still there afterwards", async () => {
  const { gateway, state, asked } = gatewayAt(
    view("removable", { run: 2, offer: undefined }),
  )
  await show(gateway)
  await press("remove")
  expect(page()).toBe("create")
  state.open = view("removable", { run: 3 })
  await settle(80)
  expect(asked).toEqual(["remove"])
  expect(page()).toBe("removable")
})

it("spec_awsdep_020_stays on the page while a cancelled creation is taken back", async () => {
  const { gateway, state } = gatewayAt(
    view("shown", { offer: "create", changes: [...adds], form }),
  )
  await show(gateway)
  gateway.back = async () => {
    state.open = view("looking", { run: 2 })
    return ok(state.open)
  }
  await click('[data-aws-confirm] [data-aws-action="back"]')
  expect(page()).toBe("create")
  expect(confirming()).toBeNull()
  state.open = view("offering", { offer: "create", run: 3 })
  await settle()
  expect(page()).toBe("create")
  expect(disabled("plan")).toBe(false)
})

it("spec_awsdep_020_confirms the cost of the sizes AWS was asked for", async () => {
  const { gateway, state } = gatewayAt(offering())
  await show(gateway)
  await choose("gateway-size", "t3.large")
  const large = textOf("[data-aws-total]")
  await type("gateway-address", "team.example.com")
  await type("admin-email", "admin@example.com")
  gateway.plan = async () => {
    const shown = view("shown", { offer: "create", changes: [...adds], form })
    state.open = shown
    return ok(shown)
  }
  await press("plan")
  expect(textOf("[data-aws-total]")).not.toBe(large)
  expect(confirming()?.textContent).toContain(textOf("[data-aws-total]"))
})

it("spec_awsdep_020_creates nothing while the cost of the asked sizes is still being read", async () => {
  const { gateway, state } = gatewayAt(offering())
  await show(gateway)
  await choose("gateway-size", "t3.large")
  await type("gateway-address", "team.example.com")
  await type("admin-email", "admin@example.com")
  const template = gateway.template
  let answered = () => {}
  gateway.template = async (sizes) => {
    await new Promise<void>((resolve) => {
      answered = resolve
    })
    return template(sizes)
  }
  gateway.plan = async () => {
    state.open = view("shown", { offer: "create", changes: [...adds], form })
    return ok(state.open)
  }
  await press("plan")
  const create = () =>
    confirming()?.querySelector<HTMLButtonElement>('[data-aws-action="approve"]')
  expect(create()?.disabled).toBe(true)
  expect(confirming()?.textContent).not.toContain("Estimated cost")
  answered()
  await settle()
  expect(create()?.disabled).toBe(false)
  expect(confirming()?.textContent).toContain(textOf("[data-aws-total]"))
})

it("spec_awsdep_022_says the cost is over the estimate where AWS lists no price", async () => {
  const { gateway } = gatewayAt(
    view("shown", {
      offer: "create",
      region: "ca-west-1",
      changes: [...adds],
      form,
    }),
  )
  await show(gateway)
  expect(textOf("[data-aws-unpriced]")).toContain("Pick another region.")
  expect(textOf("[data-aws-pill]")).toContain("over $")
  expect(textOf("[data-aws-total]")).toMatch(/^over \$/)
  expect(confirming()?.textContent).toContain("Over $")
})

it("spec_awsdep_021_removes no stack of a setup opened elsewhere meanwhile", async () => {
  const { gateway, state, asked } = gatewayAt(view("undone", { offer: "create", form }))
  await show(gateway)
  await press("start-over")
  state.open = view("removable", { setup: 2, profile: "other" })
  await settle(80)
  expect(asked).toEqual(["again"])
  expect(page()).toBe("removable")
})

it("spec_awsdep_021_names what AWS kept when a failed setup is opened again", async () => {
  const { gateway } = gatewayAt(
    view("removable", {
      made: [
        made("DataBlobs", "kept"),
        made("DataDatabase", "notRemoved", { reason: "In use." }),
      ],
      undoing: true,
    }),
  )
  await show(gateway)
  expect(textOf("[data-aws-kept]")).not.toBe("")
  expect(textOf("[data-aws-not-removed]")).toContain("In use.")
  expect(container.textContent).not.toContain("empty")
})

it("spec_awsdep_021_a stopped setup stops its clocks", async () => {
  const going = view("following", {
    offer: "create",
    changes: [...adds],
    form,
    made: [made("GatewayInstance", "working")],
  })
  const { gateway, state } = gatewayAt(going)
  let now = 61_000
  await act(async () => {
    root.render(
      <ClockProvider now={() => now} elapsed={() => 0}>
        <AwsSetup gateway={gateway} onBack={() => {}} onConnect={() => {}} />
      </ClockProvider>,
    )
  })
  await settle()
  expect(textOf(".aws-elapsed")).toBe("1:00")
  state.open = {
    ...going,
    trouble: { code: AwsSetupErrorCode.AwsUnavailable, message: "" },
  }
  await settle()
  now = 181_000
  await settle(1_100)
  expect(textOf(".aws-elapsed")).toBe("1:00")
})

it("shows the removal page when nobody here asked to start over", async () => {
  const { gateway, asked } = gatewayAt(view("removable"))
  await show(gateway)
  expect(page()).toBe("removable")
  expect(asked).toEqual([])
})

it("comes back to a setup that was left going", async () => {
  const { gateway } = gatewayAt(view("following"))
  await show(gateway)
  expect(page()).toBe("working")
})

it("sends the region near this computer for an account that names none", async () => {
  const { gateway, asked } = gatewayAt(undefined)
  await show(gateway)
  expect(
    container.querySelector('[data-aws-field="region"]')?.getAttribute("aria-label"),
  ).toBe("Region: Oregon")
  await pick("profile", "bare")
  expect(asked).toEqual(["begin bare us-west-2"])
})

it("asks for a region when a typed name turns out to have none", async () => {
  const { gateway, asked } = gatewayAt(undefined)
  gateway.profiles = async () =>
    ok({ items: profiles.slice(0, 1), truncated: true, regions })
  const begin = gateway.begin
  gateway.begin = async (profile, region) =>
    region === undefined
      ? { ok: false, refusal: AwsSetupErrorCode.AwsRegionNeeded }
      : begin(profile, region)
  await show(gateway)
  expect(has('[data-aws-field="region"]')).toBe(false)
  await type("profile", "zebra")
  await press("continue")
  expect(has('[data-aws-field="region"]')).toBe(true)
  await press("continue")
  expect(asked).toEqual(["begin zebra us-west-2"])
})

it("spec_awssign_001_signs in with the browser and goes on with that account", async () => {
  const { gateway, state, asked } = gatewayAt(undefined)
  const items: AwsProfile[] = []
  gateway.profiles = async () => ok({ items: [...items], truncated: false, regions })
  await show(gateway)
  await press("sign-in")
  expect(page()).toBe("sign-in")
  expect(asked).toEqual(["sign in us-west-2"])
  state.signIn = { attempt: 1, step: "waiting", url: "https://signin.example.com" }
  await settle()
  await settle()
  expect(asked.slice(1)).toEqual(["open https://signin.example.com"])
  await press("reopen")
  expect(asked.slice(2)).toEqual(["open https://signin.example.com"])
  items.push({ name: "nessa-1", region: "us-west-2", kind: "console" })
  state.signIn = { attempt: 1, step: "done", profile: "nessa-1" }
  await settle()
  expect(asked.slice(3)).toEqual(["begin nessa-1"])
  expect(page()).toBe("looking")
})

it("spec_awssign_005_asks a company sign-in for its address, an account and a role", async () => {
  const { gateway, state, asked } = gatewayAt(undefined)
  await show(gateway)
  await press("add-account")
  await press("company")
  expect(disabled("sign-in")).toBe(true)
  await type("start-url", " example.awsapps.com/start ")
  await press("sign-in")
  expect(asked).toEqual(["sign in us-west-2 example.awsapps.com/start"])
  const production = { id: "000000000000", name: "Production" }
  state.signIn = {
    attempt: 1,
    step: "account",
    accounts: [production, { id: "000000000001", name: "Sandbox" }],
    truncated: false,
  }
  await settle()
  expect(has('[data-aws-field="find-account"]')).toBe(false)
  await pick("account", "000000000000")
  state.signIn = { attempt: 1, step: "role", account: production, roles: ["Admin"] }
  await settle()
  await pick("role", "Admin")
  expect(asked.slice(1)).toEqual(["choose 000000000000", "choose 000000000000 Admin"])
})

it("finds one account among many by name", async () => {
  const { gateway, state } = gatewayAt(undefined)
  const accounts = Array.from({ length: 9 }, (_, at) => ({
    id: `00000000000${at}`,
    name: `Team ${at}`,
  }))
  state.signIn = { attempt: 1, step: "account", accounts, truncated: true }
  await show(gateway)
  await type("find-account", "team 7")
  expect(container.querySelectorAll("[data-aws-account]")).toHaveLength(1)
})

it("spec_awssign_002_leaves a sign-in without calling it a failure, and says a real one", async () => {
  const { gateway, state, asked } = gatewayAt(undefined)
  await show(gateway)
  await press("add-account")
  await press("sign-in")
  await press("cancel-sign-in")
  expect(asked.at(-1)).toBe("cancel")
  expect(page()).toBe("profiles")
  expect(has("[data-aws-sign-in-problem]")).toBe(false)
  await press("sign-in")
  state.signIn = { attempt: 2, step: "failed", cause: "notAllowed" }
  await settle()
  expect(container.querySelector("[data-aws-sign-in-problem]")?.textContent).toContain(
    "SignInLocalDevelopmentAccess",
  )
})

it("spec_awssign_002_a question goes away when its sign-in ends", async () => {
  const { gateway, state } = gatewayAt(undefined)
  await show(gateway)
  await press("add-account")
  await press("sign-in")
  state.signIn = {
    attempt: 1,
    step: "account",
    accounts: [{ id: "000000000001", name: "Sandbox" }],
  }
  await settle()
  expect(has("[data-aws-account]")).toBe(true)
  state.signIn = { attempt: 1, step: "failed", cause: "expired" }
  await settle()
  expect(has("[data-aws-account]")).toBe(false)
  expect(container.querySelector("[data-aws-sign-in-problem]")?.textContent).toContain(
    "ran out of time",
  )
})

it("spec_awssign_007_lists the saved account when its sign-in was not recorded", async () => {
  const { gateway, state } = gatewayAt(undefined)
  await show(gateway)
  await press("add-account")
  await press("sign-in")
  gateway.profiles = async () =>
    ok({
      items: [...profiles, { name: "ada", region: "us-west-2", kind: "console" }],
      truncated: false,
      regions,
    })
  state.signIn = { attempt: 1, step: "failed", cause: "notRecorded" }
  await settle()
  expect(has('[data-aws-profile="ada"]')).toBe(true)
  expect(page()).toBe("profiles")
})

it("spec_awssign_005_keeps the company's address when AWS does not know it", async () => {
  const { gateway, state } = gatewayAt(undefined)
  await show(gateway)
  await press("add-account")
  await press("company")
  await type("start-url", "compnay.awsapps.com/start")
  await press("sign-in")
  const scroller = container.querySelector<HTMLElement>("[data-aws-page]")
  if (scroller) scroller.scrollTop = 90
  state.signIn = { attempt: 1, step: "waiting", url: "https://signin.example.com" }
  await settle()
  expect(scroller?.scrollTop).toBe(0)
  state.signIn = { attempt: 1, step: "failed", cause: "unknownAddress" }
  await settle()
  const address = container.querySelector<HTMLInputElement>(
    '[data-aws-field="start-url"]',
  )
  expect(address?.value).toBe("compnay.awsapps.com/start")
  expect(document.activeElement).toBe(address)
})

it("does not go on with a sign-in that ended before this page opened", async () => {
  const { gateway, state, asked } = gatewayAt(undefined)
  state.signIn = { attempt: 1, step: "done", profile: "default" }
  await show(gateway)
  expect(page()).toBe("profiles")
  expect(asked).toEqual([])
})

it("spec_awssign_008_signs in again when the account's sign-in has ended, then goes on", async () => {
  const { gateway, state, asked } = gatewayAt(undefined)
  const begin = gateway.begin
  gateway.begin = async () => ({ ok: false, refusal: AwsSetupErrorCode.AwsSignedOut })
  await show(gateway)
  expect(has('[data-aws-action="sign-in-again"]')).toBe(false)
  await pick("profile", "default")
  expect(container.querySelector("[data-aws-message]")?.textContent).toContain(
    "Sign in again",
  )
  gateway.begin = begin
  await press("sign-in-again")
  state.signIn = { attempt: 1, step: "done", profile: "default" }
  await settle()
  expect(asked).toEqual(["renew default", "begin default"])
  expect(has("[data-aws-message]")).toBe(false)
})

it("spec_awssign_008_signs in again in the middle of a setup, then looks again", async () => {
  const { gateway, state, asked } = gatewayAt(
    view("following", {
      trouble: { code: AwsSetupErrorCode.AwsSignedOut, message: "ada" },
    }),
  )
  await show(gateway)
  expect(container.querySelector("[data-aws-trouble]")?.textContent).toBe(
    "This sign-in has ended. Sign in again to go on.",
  )
  await press("sign-in-again")
  expect(page()).toBe("sign-in")
  state.signIn = { attempt: 1, step: "done", profile: "default" }
  await settle()
  expect(asked).toEqual(["renew default", "again"])
})

it("spec_awssign_008_does not go on with a setup when someone else signed in", async () => {
  const { gateway, state, asked } = gatewayAt(
    view("following", {
      trouble: { code: AwsSetupErrorCode.AwsSignedOut, message: "ada" },
    }),
  )
  await show(gateway)
  await press("sign-in-again")
  state.signIn = { attempt: 1, step: "done", profile: "default-2" }
  await settle()
  expect(asked).toEqual(["renew default"])
  expect(container.querySelector("[data-aws-message]")?.textContent).toBe(
    "You signed in as someone else, saved as default-2. This setup belongs to default.",
  )
})

it("says when the gateway stops answering during a sign-in, and when it lost it", async () => {
  const { gateway, state } = gatewayAt(undefined)
  await show(gateway)
  await press("add-account")
  await press("sign-in")
  const read = gateway.signIn.read
  gateway.signIn.read = async () => ({ ok: false, refusal: undefined })
  await settle()
  expect(container.querySelector("[data-aws-lost]")).not.toBeNull()
  state.signIn = undefined
  gateway.signIn.read = read
  await settle()
  expect(container.querySelector("[data-aws-lost]")).toBeNull()
  expect(container.querySelector("[data-aws-sign-in-problem]")?.textContent).toBe(
    "Nessa restarted, which ended the sign-in. Sign in again.",
  )
})

it("asks again after a sign-in could not be read, until the gateway answers", async () => {
  const { gateway } = gatewayAt(undefined)
  const read = gateway.signIn.read
  gateway.signIn.read = async () => ({ ok: false, refusal: undefined })
  await show(gateway)
  expect(container.querySelector("[data-aws-lost]")).not.toBeNull()
  gateway.signIn.read = read
  await settle()
  expect(container.querySelector("[data-aws-lost]")).toBeNull()
})

it("moves focus with each question of a sign-in, and to the button it opened", async () => {
  const { gateway, state } = gatewayAt(undefined)
  await show(gateway)
  const add = container.querySelector<HTMLButtonElement>(
    '[data-aws-action="add-account"]',
  )
  add?.focus()
  await press("add-account")
  expect(document.activeElement?.getAttribute("data-aws-action")).toBe("sign-in")
  await press("sign-in")
  const sheet = () => container.querySelector(".aws-page")
  state.signIn = { attempt: 1, step: "waiting", url: "https://signin.example.com" }
  await settle()
  expect(document.activeElement).toBe(sheet())
  state.signIn = {
    attempt: 1,
    step: "account",
    accounts: [{ id: "000000000001", name: "Sandbox" }],
  }
  await settle()
  expect(document.activeElement).toBe(sheet())
  expect(sheet()?.textContent).toContain("Which account?")
})

it("says when there are more roles than it lists", async () => {
  const { gateway, state } = gatewayAt(undefined)
  state.signIn = {
    attempt: 1,
    step: "role",
    account: { id: "000000000001", name: "Sandbox" },
    roles: ["Admin"],
    truncated: true,
  }
  await show(gateway)
  expect(container.querySelector(".aws-note")?.textContent).toContain("more roles")
})

it("says why AWS refused and stays on the profiles", async () => {
  const { gateway } = gatewayAt(undefined)
  gateway.begin = async () => ({ ok: false, refusal: AwsSetupErrorCode.AwsDenied })
  await show(gateway)
  await pick("profile", "default")
  expect(page()).toBe("profiles")
  expect(container.querySelector("[data-aws-message]")?.textContent).toContain(
    "AWS refused this account",
  )
})

it("drops an answer that was asked before the one it shows", async () => {
  const { gateway } = gatewayAt(view("looking"))
  await show(gateway)
  expect(page()).toBe("looking")
  let release: (answer: AwsAnswer<AwsSetupView | undefined>) => void = () => {}
  let reads = 0
  gateway.read = () => {
    reads += 1
    return new Promise((resolve) => {
      release = resolve
    })
  }
  await settle()
  expect(reads).toBeGreaterThan(0)
  await press("stop")
  expect(page()).toBe("profiles")
  await act(async () => release(ok(view("looking"))))
  await settle()
  expect(page()).toBe("profiles")
})

it("reads the setup again when a press names one that moved on", async () => {
  const { gateway, state } = gatewayAt(view("shown", { offer: "create" }))
  await show(gateway)
  gateway.approve = async () => {
    state.open = view("offering", { offer: "create", run: 2 })
    return { ok: false, refusal: AwsSetupErrorCode.AwsSetupMovedOn }
  }
  await press("approve")
  expect(page()).toBe("create")
  expect(container.querySelector("[data-aws-message]")).toBeNull()
})

it("shows what AWS said went wrong and offers another look", async () => {
  const { gateway, asked } = gatewayAt(
    view("undone", {
      offer: "create",
      trouble: { code: "aws_stack_stuck", message: "The bucket name is taken." },
    }),
  )
  await show(gateway)
  expect(page()).toBe("undone")
  expect(container.querySelector("[data-aws-trouble]")?.textContent).toBe(
    "The bucket name is taken.",
  )
  await press("start-over")
  expect(asked).toEqual(["again"])
})

it("closes the setup to use another profile", async () => {
  const { gateway, asked } = gatewayAt(view("foreign"))
  await show(gateway)
  expect(page()).toBe("foreign")
  await press("another-profile")
  expect(asked).toEqual(["close"])
  expect(page()).toBe("profiles")
})

const refused = { ok: false } as const
const has = (selector: string) => container.querySelector(selector) !== null
const disabled = (action: string) =>
  container.querySelector<HTMLButtonElement>(`[data-aws-action="${action}"]`)?.disabled

it("does not read no answer as no setup: it offers no profile until it has read", async () => {
  const { gateway } = gatewayAt(view("executing"))
  const read = gateway.read
  gateway.read = async () => refused
  await show(gateway)
  expect(page()).toBe("failed")
  expect(has("[data-aws-profile]")).toBe(false)
  gateway.read = read
  await press("read")
  expect(page()).toBe("working")
})

it("does not read unread profiles as none, and asks again", async () => {
  const { gateway } = gatewayAt(undefined)
  const list = gateway.profiles
  gateway.profiles = async () => refused
  await show(gateway)
  expect(has("[data-aws-profiles-unread]")).toBe(true)
  expect(has("[data-aws-start]")).toBe(false)
  gateway.profiles = list
  await press("read-profiles")
  expect(has('[data-aws-profile="default"]')).toBe(true)
})

it("says when the address could not be read, and reads it again", async () => {
  const { gateway } = gatewayAt(view("ready"))
  const served = gateway.served
  gateway.served = async () => refused
  await show(gateway)
  expect(disabled("connect")).toBe(true)
  expect(container.querySelector("[data-aws-address]")?.textContent).toBe(
    "Nessa could not read its address.",
  )
  gateway.served = served
  await press("read-address")
  expect(container.querySelector("[data-aws-address]")?.textContent).toBe(
    "team.example.com",
  )
  expect(disabled("connect")).toBe(false)
})

it("shows the profile the gateway is looking at, not the one last picked here", async () => {
  const { gateway } = gatewayAt(view("looking", { profile: "bare" }))
  await show(gateway)
  const rows = [...container.querySelectorAll("[data-aws-profile]")]
  const looking = rows.filter((row) => row.textContent?.includes("Looking for Nessa"))
  expect(looking.map((row) => row.getAttribute("data-aws-profile"))).toEqual(["bare"])
})

it("keeps the setup it knows and says so while the gateway does not answer", async () => {
  const { gateway, state } = gatewayAt(view("following"))
  await show(gateway)
  const read = gateway.read
  gateway.read = async () => refused
  await settle()
  expect(page()).toBe("working")
  expect(has("[data-aws-lost]")).toBe(true)
  state.open = view("ready")
  gateway.read = read
  await settle()
  expect(page()).toBe("ready")
  expect(has("[data-aws-lost]")).toBe(false)
})

it("asks for one read at a time", async () => {
  const { gateway } = gatewayAt(view("following"))
  let open = 0
  let most = 0
  gateway.read = async () => {
    open += 1
    most = Math.max(most, open)
    await new Promise((resolve) => setTimeout(resolve, 20))
    open -= 1
    return ok(view("following"))
  }
  await show(gateway)
  await settle(120)
  expect(most).toBe(1)
})

it("reads the setup again after any press the gateway refused", async () => {
  const { gateway, state } = gatewayAt(view("foreign"))
  gateway.close = async () => {
    state.open = undefined
    return { ok: false, refusal: AwsSetupErrorCode.AuditUnavailable }
  }
  await show(gateway)
  await press("another-profile")
  expect(page()).toBe("profiles")
  expect(container.querySelector("[data-aws-message]")?.textContent).toContain(
    "could not keep its record",
  )
})

it("names an address that is no origin as it was given", async () => {
  const { gateway } = gatewayAt(view("ready"))
  gateway.served = async () => ok({ origin: "not an origin" })
  const onConnect = await show(gateway)
  await press("connect")
  expect(onConnect).toHaveBeenCalledWith("not an origin")
})

it("does not let a read asked during a slow press outrank the press's answer", async () => {
  const { gateway, state } = gatewayAt(undefined)
  await show(gateway)
  const begin = gateway.begin
  gateway.begin = async () => refused
  const read = gateway.read
  gateway.read = async () => refused
  await pick("profile", "default")
  expect(has("[data-aws-lost]")).toBe(true)
  gateway.read = read
  let reads = 0
  gateway.read = async () => {
    reads += 1
    return ok(state.open)
  }
  gateway.begin = async (profile, region) => {
    await new Promise((resolve) => setTimeout(resolve, 40))
    return begin(profile, region)
  }
  const before = reads
  const button = container.querySelector<HTMLButtonElement>(
    '[data-aws-profile="default"]',
  )
  expect(button).not.toBeNull()
  await act(async () => button?.click())
  await settle(25)
  expect(reads).toBe(before)
  await settle(60)
  expect(page()).toBe("looking")
})

it("moves focus to the new page when the one that held it is gone", async () => {
  const { gateway } = gatewayAt(view("foreign"))
  await show(gateway)
  const button = container.querySelector<HTMLButtonElement>(
    '[data-aws-action="another-profile"]',
  )
  button?.focus()
  await press("another-profile")
  expect(page()).toBe("profiles")
  expect(document.activeElement?.classList.contains("aws-page")).toBe(true)
})

it("keeps one status region and fills it, instead of adding one already filled", async () => {
  const { gateway } = gatewayAt(undefined)
  gateway.begin = async () => ({ ok: false, refusal: AwsSetupErrorCode.AwsDenied })
  await show(gateway)
  const region = container.querySelector('[role="status"]')
  expect(region?.textContent).toBe("")
  await pick("profile", "default")
  expect(container.querySelector('[role="status"]')).toBe(region)
  expect(region?.textContent).toContain("AWS refused this account")
})

it("says when the stack names no address", async () => {
  const { gateway } = gatewayAt(view("ready"))
  gateway.served = async () => ok({})
  await show(gateway)
  expect(container.querySelector("[data-aws-address]")?.textContent).toBe(
    "The stack names no address yet.",
  )
  expect(disabled("connect")).toBe(true)
})

it("offers no retry on a gateway that does not set up AWS", async () => {
  const { gateway } = gatewayAt(undefined)
  gateway.read = async () => ({
    ok: false,
    refusal: AwsSetupErrorCode.NotSupported,
  })
  await show(gateway)
  expect(page()).toBe("failed")
  expect(has('[data-aws-action="read"]')).toBe(false)
})

const stuck = { code: "aws_unavailable", message: "AWS did not answer in time." }

it.each([
  ["looking", undefined, "looking"],
  ["planning", "create", "create"],
  ["planning", "update", "update"],
  ["following", undefined, "working"],
  ["removing", undefined, "removing"],
] as const)(
  "offers another look when the gateway stopped while %s (%s)",
  async (step, offer, shown) => {
    const { gateway, asked } = gatewayAt(
      view(step, { ...(offer ? { offer } : {}), trouble: stuck }),
    )
    let reads = 0
    const read = gateway.read
    gateway.read = async () => {
      reads += 1
      return read()
    }
    await show(gateway)
    expect(page()).toBe(shown)
    expect(container.querySelector("[data-aws-trouble]")?.textContent).toBe(
      "AWS did not answer in time.",
    )
    expect(has('[data-aws-action="plan"]')).toBe(false)
    expect(has('[data-aws-action="continue"]')).toBe(false)
    const before = reads
    await settle(40)
    expect(reads).toBe(before)
    await press("again")
    expect(asked).toEqual(["again"])
  },
)

it("says where to point the name while the gateway is being asked", async () => {
  const { gateway } = gatewayAt(view("verifying"))
  gateway.served = async () =>
    ok({ origin: "https://team.example.com", pointAt: "203.0.113.10", recorded: false })
  await show(gateway)
  expect(container.querySelector("[data-aws-point]")?.textContent).toBe(
    "Nessa made no DNS record for team.example.com. Point it at 203.0.113.10 where you keep its DNS.",
  )
})

it("says nothing about pointing the name when the stack made its record", async () => {
  const { gateway } = gatewayAt(view("verifying"))
  await show(gateway)
  expect(container.querySelector("[data-aws-point]")).toBeNull()
})

it("does not ask where the gateway answers before the stack has settled", async () => {
  const { gateway } = gatewayAt(view("following"))
  let asks = 0
  gateway.served = async () => {
    asks += 1
    return ok({})
  }
  await show(gateway)
  expect(asks).toBe(0)
})

it("names the address to point at when the gateway does not answer", async () => {
  const { gateway } = gatewayAt(view("notServing"))
  gateway.served = async () =>
    ok({ origin: "https://team.example.com", pointAt: "203.0.113.10", recorded: false })
  await show(gateway)
  expect(container.querySelector("[data-aws-point]")?.textContent).toContain(
    "Point it at 203.0.113.10",
  )
})

it("names the enterprise server when a setup with an enterprise is not ready", async () => {
  const signIn = {
    issuer: "https://acme.okta.com",
    clientId: "client-1",
    enterpriseName: "Acme Group",
  }
  for (const [named, asked] of [
    [true, { ...form, signIn }],
    [false, form],
  ] as const) {
    const { gateway } = gatewayAt(view("notServing", { form: asked }))
    await show(gateway)
    expect(container.textContent).toContain("Nessa is not ready yet")
    expect(container.querySelector("[data-aws-enterprise-waiting]") !== null).toBe(named)
    act(() => root.unmount())
    root = createRoot(container)
  }
})

it("says so when it could not read where the name should point", async () => {
  const { gateway } = gatewayAt(view("notServing"))
  gateway.served = async () => refused
  await show(gateway)
  expect(container.querySelector("[data-aws-point]")?.textContent).toBe(
    "Nessa could not read where its name should point.",
  )
})

it("says the record may be kept elsewhere when the gateway does not answer", async () => {
  const { gateway } = gatewayAt(view("notServing"))
  await show(gateway)
  expect(container.querySelector("[data-aws-point]")?.textContent).toContain(
    "If its DNS is kept somewhere else, point it at 203.0.113.10 there.",
  )
})
