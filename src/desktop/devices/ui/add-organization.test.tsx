// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { HostedSignIn } from "@nessa/client"
import { ClockProvider } from "../../../clock"
import type { GatewayRegistryPort } from "../../workspace/application/gateway-registry"
import type { HostedReturn } from "../adapters/hosted-return"
import { AddOrganization, organizationOrigin } from "./add-organization"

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
  vi.restoreAllMocks()
})

function signInThat(authorization: () => Promise<never>): HostedSignIn {
  return {
    origin: "https://team.example.com",
    descriptor: {
      issuer: "https://idp.example.com",
      clientId: "c",
      audience: "c",
      scopes: [],
    },
    authorization,
  } as unknown as HostedSignIn
}

async function press(selector: string) {
  const button = container.querySelector<HTMLButtonElement>(selector)
  if (!button) throw new Error(`no ${selector}`)
  await act(async () => button.click())
}

it("lets go of the return address when the provider cannot be reached", async () => {
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(
    signInThat(() =>
      Promise.reject(new Error("the identity provider could not be reached")),
    ),
  )
  const returns: HostedReturn[] = []
  const hostedReturn = async () => {
    const back: HostedReturn = {
      redirectUri: "http://127.0.0.1:4000/callback",
      wait: () => new Promise<string>(() => {}),
      cancel: vi.fn(),
    }
    returns.push(back)
    return back
  }
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <AddOrganization
          registry={{ add: vi.fn() } as unknown as GatewayRegistryPort}
          hostedReturn={hostedReturn}
          openInBrowser={vi.fn()}
          onBack={vi.fn()}
          onDone={vi.fn()}
        />
      </ClockProvider>,
    ),
  )
  const input = container.querySelector<HTMLInputElement>("[data-organization-address]")
  if (!input) throw new Error("no address field")
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, "team.example.com")
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () =>
    container
      .querySelector("form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
  )
  await press('[data-organization-action="sign-in"]')
  await press('[data-organization-action="sign-in"]')
  expect(returns).toHaveLength(2)
  for (const back of returns) expect(back.cancel).toHaveBeenCalled()
  expect(container.querySelector("[data-organization-message]")?.textContent).toBe(
    "the identity provider could not be reached",
  )
})

it("reads a typed address as the gateway's https origin", () => {
  expect(organizationOrigin("team.example.com")).toBe("https://team.example.com")
  expect(organizationOrigin("wss://team.example.com/")).toBe("https://team.example.com")
  expect(organizationOrigin("ws://127.0.0.1:4100")).toBe("http://127.0.0.1:4100")
  expect(organizationOrigin("http://team.example.com")).toBeUndefined()
  expect(organizationOrigin("https://a@team.example.com")).toBeUndefined()
})
