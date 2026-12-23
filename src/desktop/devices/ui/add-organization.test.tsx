// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { HostedSignIn } from "@nessa/client/internal"
import { ClockProvider } from "../../../clock"
import type { GatewayRegistryPort } from "../../workspace/application/gateway-registry"
import type { HostedReturn } from "../adapters/hosted-return"
import { AddOrganization, organizationOrigin, socketUrl } from "./add-organization"
import { normalizeGatewayUrl } from "../../workspace/model/gateway-id"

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
    verifyRedirect: async () => {},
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
          surface="page"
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

it("never adds the gateway when the sign-in is cancelled while its code is exchanged", async () => {
  let exchanged: (tokens: unknown) => void = () => {}
  const signIn = {
    ...signInThat(() => Promise.reject(new Error("unused"))),
    authorization: async () => ({
      url: "https://idp.example.com/authorize",
      request: {},
    }),
    complete: () =>
      new Promise((resolve) => {
        exchanged = resolve
      }),
  } as unknown as HostedSignIn
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(signIn)
  const add = vi.fn(async () => {})
  const onDone = vi.fn()
  const hostedReturn = async (): Promise<HostedReturn> => ({
    redirectUri: "http://127.0.0.1:4000/callback",
    wait: async () => "http://127.0.0.1:4000/callback?code=c&state=s",
    cancel: vi.fn(),
  })
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <AddOrganization
          registry={{ add } as unknown as GatewayRegistryPort}
          hostedReturn={hostedReturn}
          openInBrowser={vi.fn()}
          onBack={vi.fn()}
          onDone={onDone}
          surface="page"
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
  await press('[data-organization-action="back"]')
  await act(async () =>
    exchanged({ token: "e30.e30.sig", expiresAt: 2_000, refreshToken: "r" }),
  )
  expect(add).not.toHaveBeenCalled()
  expect(onDone).not.toHaveBeenCalled()
})

it("offers the provider's page again from a press, for a browser that blocked the tab opened after discovery", async () => {
  const signIn = {
    ...signInThat(() => Promise.reject(new Error("unused"))),
    authorization: async () => ({
      url: "https://idp.example.com/authorize?state=s",
      request: {},
    }),
    complete: () => new Promise(() => {}),
  } as unknown as HostedSignIn
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(signIn)
  const openInBrowser = vi.fn()
  const hostedReturn = async (): Promise<HostedReturn> => ({
    redirectUri: "https://team.example.com/hosted-return.html",
    wait: () => new Promise<string>(() => {}),
    cancel: vi.fn(),
  })
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <AddOrganization
          registry={{ add: vi.fn() } as unknown as GatewayRegistryPort}
          hostedReturn={hostedReturn}
          openInBrowser={openInBrowser}
          onBack={vi.fn()}
          onDone={vi.fn()}
          surface="page"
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
  expect(openInBrowser).toHaveBeenCalledTimes(1)
  await press('[data-organization-action="open-provider"]')
  expect(openInBrowser).toHaveBeenCalledTimes(2)
  expect(openInBrowser).toHaveBeenLastCalledWith(
    "https://idp.example.com/authorize?state=s",
  )
})

it("reads a typed address or invite link as the gateway's https origin", () => {
  expect(organizationOrigin("team.example.com")).toBe("https://team.example.com")
  expect(organizationOrigin("https://team.example.com/invite/abc123")).toBe(
    "https://team.example.com",
  )
  expect(organizationOrigin("https://team.example.com/join?token=xyz#start")).toBe(
    "https://team.example.com",
  )
  expect(organizationOrigin("team.example.com/invite/abc123")).toBe(
    "https://team.example.com",
  )
  expect(organizationOrigin("http://127.0.0.1:4100/invite/abc123")).toBe(
    "http://127.0.0.1:4100",
  )
  expect(organizationOrigin("wss://team.example.com/")).toBe("https://team.example.com")
  expect(organizationOrigin("ws://127.0.0.1:4100")).toBe("http://127.0.0.1:4100")
  expect(organizationOrigin("http://team.example.com")).toBeUndefined()
  expect(organizationOrigin("https://a@team.example.com")).toBeUndefined()
  expect(organizationOrigin("http://localhost:8080")).toBeUndefined()
  expect(organizationOrigin("http://[::1]:8080")).toBe("http://[::1]:8080")
  expect(organizationOrigin("not an address")).toBeUndefined()
  expect(organizationOrigin("https://team.example.com/invite/a b")).toBeUndefined()
})

it("passes the added gatewayId to onDone after sign-in completes", async () => {
  const signIn = {
    ...signInThat(() => Promise.reject(new Error("unused"))),
    authorization: async () => ({
      url: "https://idp.example.com/authorize?state=s",
      request: { state: "s" },
    }),
    complete: async () => ({
      token: "e30.e30.sig",
      expiresAt: 2_000,
      refreshToken: "r",
    }),
  } as unknown as HostedSignIn
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(signIn)
  const add = vi.fn(async () => ({
    gatewayId: "org-acme",
    label: "team.example.com",
    url: "wss://team.example.com/",
    isLocal: false,
    status: "connected" as const,
    updatedAtMs: 1_000,
  }))
  const onDone = vi.fn()
  const hostedReturn = async (): Promise<HostedReturn> => ({
    redirectUri: "http://127.0.0.1:4000/callback",
    wait: async () => "http://127.0.0.1:4000/callback?code=c&state=s",
    cancel: vi.fn(),
  })
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <AddOrganization
          registry={{ add } as unknown as GatewayRegistryPort}
          hostedReturn={hostedReturn}
          openInBrowser={vi.fn()}
          onBack={vi.fn()}
          onDone={onDone}
          surface="page"
        />
      </ClockProvider>,
    ),
  )
  const input = container.querySelector<HTMLInputElement>("[data-organization-address]")
  if (!input) throw new Error("no address field")
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, "https://team.example.com/invite/abc123")
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () =>
    container
      .querySelector("form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
  )
  await press('[data-organization-action="sign-in"]')
  expect(add).toHaveBeenCalledTimes(1)
  expect(onDone).toHaveBeenCalledWith("org-acme")
})

it("accepts only an address whose socket the registry keeps, before anyone signs in", () => {
  const typed = [
    "team.example.com",
    "team.example.com:8443",
    "https://team.example.com/path",
    "https://team.example.com/invite/abc123",
    "https://team.example.com/join?token=xyz",
    "wss://team.example.com",
    "http://team.example.com",
    "http://localhost:8080",
    "http://LOCALHOST",
    "http://127.0.0.1:4100",
    "ws://127.0.0.1",
    "http://[::1]",
    "http://127.0.0.2",
    "ftp://team.example.com",
    "https://u:p@team.example.com",
    "",
    "not a url",
  ]
  for (const each of typed) {
    const origin = organizationOrigin(each)
    if (origin !== undefined)
      expect(normalizeGatewayUrl(socketUrl(origin)), each).not.toBeNull()
  }
})

it("tells the person when the provider refuses the app's return address", async () => {
  const { HostedSignInError, HOSTED_REDIRECT_REFUSED_MESSAGE } =
    await import("@nessa/client/internal")
  const probeRedirect = vi.fn(async () => null)
  const verifyRedirect = vi.fn(async () => {
    throw new HostedSignInError("redirect_refused", HOSTED_REDIRECT_REFUSED_MESSAGE)
  })
  const authorization = vi.fn(async () => ({
    url: "https://idp.example.com/authorize?redirect_uri=http%3A%2F%2F127.0.0.1%3A27420%2Fcallback",
    request: {},
  }))
  const signIn = {
    ...signInThat(() => Promise.reject(new Error("unused"))),
    verifyRedirect,
    authorization,
  } as unknown as HostedSignIn
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(signIn)
  const openInBrowser = vi.fn()
  const cancel = vi.fn()
  const hostedReturn = async (): Promise<HostedReturn> => ({
    redirectUri: "http://127.0.0.1:27420/callback",
    probeRedirect,
    wait: () => new Promise<string>(() => {}),
    cancel,
  })
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <AddOrganization
          registry={{ add: vi.fn() } as unknown as GatewayRegistryPort}
          hostedReturn={hostedReturn}
          openInBrowser={openInBrowser}
          onBack={vi.fn()}
          onDone={vi.fn()}
          surface="page"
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
  expect(verifyRedirect).toHaveBeenCalledWith("http://127.0.0.1:27420/callback", {
    probe: probeRedirect,
  })
  expect(authorization).not.toHaveBeenCalled()
  expect(openInBrowser).not.toHaveBeenCalled()
  expect(cancel).toHaveBeenCalled()
  expect(container.querySelector("[data-organization-message]")?.textContent).toBe(
    HOSTED_REDIRECT_REFUSED_MESSAGE,
  )
})

async function renderCard(surface: "dialog" | "cover" | "page", onBack = vi.fn()) {
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <AddOrganization
          registry={{ add: vi.fn() } as unknown as GatewayRegistryPort}
          hostedReturn={async () => ({
            redirectUri: "http://127.0.0.1:4000/callback",
            wait: () => new Promise<string>(() => {}),
            cancel: vi.fn(),
          })}
          openInBrowser={vi.fn()}
          onBack={onBack}
          onDone={vi.fn()}
          surface={surface}
        />
      </ClockProvider>,
    ),
  )
  return onBack
}

async function type(text: string) {
  const input = container.querySelector<HTMLInputElement>("[data-organization-address]")
  if (!input) throw new Error("no address field")
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, text)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

function stepShown() {
  return container
    .querySelector('[data-devices-page="add-organization"]')
    ?.getAttribute("data-organization-step")
}

it("[ORGCARD-002|test|back-keeps-the-link] goes back from the organization's sign-in to the field, keeping what was typed", async () => {
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(
    signInThat(() => Promise.reject(new Error("unused"))),
  )
  await renderCard("dialog")
  expect(container.querySelector('[data-organization-action="back"]')).toBeNull()
  await type("team.example.com")
  await press('[data-organization-action="check"]')
  expect(stepShown()).toBe("ready")
  expect(container.querySelector("h2")?.textContent).toBe("Join team.example.com")
  expect(
    container.querySelector('[data-organization-action="sign-in"]')?.textContent,
  ).toBe("Sign in with idp.example.com")
  await press('[data-organization-action="back"]')
  expect(stepShown()).toBe("address")
  expect(
    container.querySelector<HTMLInputElement>("[data-organization-address]")?.value,
  ).toBe("team.example.com")
})

it("[ORGCARD-003|test|a-typed-problem-clears-on-typing] says what is wrong with what was typed and clears it once the person types again", async () => {
  await renderCard("dialog")
  expect(
    container.querySelector<HTMLButtonElement>('[data-organization-action="check"]')
      ?.disabled,
  ).toBe(true)
  await type("not an address")
  await press('[data-organization-action="check"]')
  expect(container.querySelector("[data-organization-message]")?.textContent).toBe(
    "That isn’t an invite link or an organization’s address.",
  )
  await type("team.example.com")
  expect(container.querySelector("[data-organization-message]")).toBeNull()
})

it("[ORGCARD-001|test|leaves-from-the-first-step-only-on-a-cover] leaves the card from its first step only where the card is the whole page", async () => {
  const fromCover = await renderCard("cover")
  await press('[data-organization-action="back"]')
  expect(fromCover).toHaveBeenCalledTimes(1)

  const fromPage = await renderCard("page")
  expect(container.querySelector('[data-organization-action="back"]')).toBeNull()
  expect(container.querySelector('[data-devices-action="back"]')).not.toBeNull()
  expect(fromPage).not.toHaveBeenCalled()

  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(
    signInThat(() => Promise.reject(new Error("unused"))),
  )
  await type("team.example.com")
  await press('[data-organization-action="check"]')
  expect(container.querySelector('[data-organization-action="back"]')).not.toBeNull()
  expect(container.querySelector('[data-devices-action="back"]')).toBeNull()
})

it("[ORGCARD-001|test|leaves-from-the-first-step-only-on-a-cover] offers no way out while the organization is being added", async () => {
  const signIn = {
    ...signInThat(() => Promise.reject(new Error("unused"))),
    authorization: async () => ({
      url: "https://idp.example.com/authorize?state=s",
      request: { state: "s" },
    }),
    complete: async () => ({ token: "e30.e30.sig", expiresAt: 2_000, refreshToken: "r" }),
  } as unknown as HostedSignIn
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(signIn)
  for (const surface of ["cover", "page"] as const) {
    const onBack = vi.fn()
    await act(async () =>
      root.render(
        <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
          <AddOrganization
            key={surface}
            registry={
              { add: () => new Promise(() => {}) } as unknown as GatewayRegistryPort
            }
            hostedReturn={async () => ({
              redirectUri: "http://127.0.0.1:4000/callback",
              wait: async () => "http://127.0.0.1:4000/callback?code=c&state=s",
              cancel: vi.fn(),
            })}
            openInBrowser={vi.fn()}
            onBack={onBack}
            onDone={vi.fn()}
            surface={surface}
          />
        </ClockProvider>,
      ),
    )
    await type("team.example.com")
    await press('[data-organization-action="check"]')
    await press('[data-organization-action="sign-in"]')
    expect(stepShown()).toBe("adding")
    expect(container.querySelector('[data-organization-action="back"]')).toBeNull()
    expect(container.querySelector('[data-devices-action="back"]')).toBeNull()
  }
})

it("[ORGCARD-002|test|back-keeps-the-link] keeps focus in the card when a step changes", async () => {
  vi.spyOn(HostedSignIn, "forGateway").mockResolvedValue(
    signInThat(() => new Promise<never>(() => {})),
  )
  await renderCard("dialog")
  expect(document.activeElement?.hasAttribute("data-organization-address")).toBe(true)
  await type("team.example.com")
  await press('[data-organization-action="check"]')
  expect(document.activeElement?.getAttribute("data-organization-action")).toBe("sign-in")
  await press('[data-organization-action="sign-in"]')
  expect(document.activeElement?.classList.contains("organization-card-title")).toBe(true)
  await press('[data-organization-action="back"]')
  expect(document.activeElement?.getAttribute("data-organization-action")).toBe("sign-in")
  await press('[data-organization-action="back"]')
  expect(document.activeElement?.hasAttribute("data-organization-address")).toBe(true)
})

it("[ORGCARD-002|test|back-keeps-the-link] leaves focus where the person put it when a late answer moves the step", async () => {
  let found: (signIn: HostedSignIn) => void = () => {}
  vi.spyOn(HostedSignIn, "forGateway").mockReturnValue(
    new Promise((resolve) => {
      found = resolve
    }),
  )
  await renderCard("dialog")
  const outside = document.createElement("button")
  document.body.append(outside)
  await type("team.example.com")
  await press('[data-organization-action="check"]')
  outside.focus()
  await act(async () => found(signInThat(() => Promise.reject(new Error("unused")))))
  expect(stepShown()).toBe("ready")
  expect(document.activeElement).toBe(outside)
  outside.remove()
})
