// @vitest-environment jsdom
import {
  AwsSetupErrorCode,
  type AwsProfile,
  type AwsSetupView,
} from "@nessa/client/internal"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { AwsAnswer, AwsSetupGateway } from "../adapters/aws-setup-gateway"
import { AwsSetup } from "./aws-setup"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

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
    truncated: false,
    ...more,
  }
}

const ok = <T,>(value: T): AwsAnswer<T> => ({ ok: true, value })

/** A gateway whose open setup the test moves by hand. */
function gatewayAt(open: AwsSetupView | undefined) {
  const state = { open }
  const asked: string[] = []
  const answer = (name: string, next: () => AwsSetupView) => async () => {
    asked.push(name)
    state.open = next()
    return ok(state.open)
  }
  const gateway: AwsSetupGateway = {
    pollMs: 5,
    profiles: async () => ok({ profiles, truncated: false }),
    read: async () => ok(state.open),
    begin: async (profile, region) => {
      asked.push(`begin ${profile} ${region ?? ""}`.trim())
      state.open = view("looking", { profile, region: region ?? "us-west-2" })
      return ok(state.open)
    },
    plan: async (seen, form) => {
      asked.push(`plan ${JSON.stringify(form ?? null)}`)
      state.open = { ...seen, step: "planning" }
      return ok(state.open)
    },
    back: answer("back", () => view("offering", { offer: "create", run: 2 })),
    approve: answer("approve", () => view("executing")),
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
  return { gateway, state, asked }
}

async function settle(ms = 30) {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, ms))
  })
}

async function show(gateway: AwsSetupGateway, onConnect = vi.fn()) {
  await act(async () => {
    root.render(<AwsSetup gateway={gateway} onBack={() => {}} onConnect={onConnect} />)
  })
  await settle()
  return onConnect
}

const page = () =>
  container.querySelector("[data-aws-page]")?.getAttribute("data-aws-page")

async function press(action: string) {
  const button = container.querySelector<HTMLButtonElement>(
    `[data-aws-action="${action}"]`,
  )
  if (!button) throw new Error(`no ${action}`)
  await act(async () => button.click())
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
    "us-west-2 · signs in with SSO",
  )

  await press("continue")
  expect(asked).toEqual(["begin default"])
  expect(page()).toBe("looking")

  state.open = view("offering", { offer: "create" })
  await settle()
  expect(page()).toBe("create")
  expect(
    container.querySelectorAll("[data-aws-parts] [data-slot=settings-row]"),
  ).toHaveLength(8)
  expect(
    container.querySelector<HTMLButtonElement>('[data-aws-action="plan"]')?.disabled,
  ).toBe(true)

  await type("gateway-address", "team.example.com")
  await type("admin-email", "admin@example.com")
  await press("plan")
  expect(asked.at(-1)).toBe(
    'plan {"gatewayAddress":"team.example.com","adminEmail":"admin@example.com"}',
  )

  state.open = view("shown", {
    offer: "create",
    changes: [
      { action: "add", logicalId: "Vpc", kind: "AWS::EC2::VPC", replaces: false },
      {
        action: "add",
        logicalId: "Pool",
        kind: "AWS::Cognito::UserPool",
        replaces: false,
      },
    ],
  })
  await settle()
  expect(page()).toBe("review")
  expect(
    [...container.querySelectorAll("[data-aws-part]")].map((row) =>
      row.getAttribute("data-aws-part"),
    ),
  ).toEqual(["network", "sign-in"])

  await press("approve")
  expect(page()).toBe("working")
  state.open = view("verifying")
  await settle()
  expect(
    [...container.querySelectorAll("[data-aws-work-row]")].map((row) =>
      row.getAttribute("data-state"),
    ),
  ).toEqual(["done", "done", "working"])

  state.open = view("ready")
  await settle()
  expect(page()).toBe("ready")
  expect(container.querySelector("[data-aws-address]")?.textContent).toBe(
    "team.example.com",
  )
  await press("connect")
  expect(onConnect).toHaveBeenCalledWith("team.example.com")
})

it("comes back to a setup that was left going", async () => {
  const { gateway } = gatewayAt(view("following"))
  await show(gateway)
  expect(page()).toBe("working")
})

it("asks for a region when the profile names none", async () => {
  const { gateway, asked } = gatewayAt(undefined)
  await show(gateway)
  const bare = container.querySelector<HTMLElement>('[data-aws-profile="bare"]')
  await act(async () => bare?.click())
  expect(
    container.querySelector<HTMLButtonElement>('[data-aws-action="continue"]')?.disabled,
  ).toBe(true)
  await type("region", "eu-west-1")
  await press("continue")
  expect(asked).toEqual(["begin bare eu-west-1"])
})

it("says why AWS refused and stays on the profiles", async () => {
  const { gateway } = gatewayAt(undefined)
  gateway.begin = async () => ({ ok: false, refusal: AwsSetupErrorCode.AwsDenied })
  await show(gateway)
  await press("continue")
  expect(page()).toBe("profiles")
  expect(container.querySelector("[data-aws-message]")?.textContent).toContain(
    "AWS refused this profile",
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
      trouble: { code: "aws_stack_stuck", message: "The bucket name is taken." },
    }),
  )
  await show(gateway)
  expect(page()).toBe("undone")
  expect(container.querySelector("[data-aws-trouble]")?.textContent).toBe(
    "The bucket name is taken.",
  )
  await press("again")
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
  expect(has('[data-aws-action="continue"]')).toBe(false)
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
  expect(has("[data-aws-empty]")).toBe(false)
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
  const checked = container.querySelector('[role="radio"][aria-checked="true"]')
  expect(
    checked?.querySelector("[data-aws-profile]")?.getAttribute("data-aws-profile"),
  ).toBe("bare")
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
    return { ok: false, refusal: AwsSetupErrorCode.AwsAuditUnavailable }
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
  await press("continue")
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
    '[data-aws-action="continue"]',
  )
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
  await press("continue")
  expect(container.querySelector('[role="status"]')).toBe(region)
  expect(region?.textContent).toContain("AWS refused this profile")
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
    refusal: AwsSetupErrorCode.AwsSetupUnavailable,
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
