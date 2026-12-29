// @vitest-environment jsdom
import { HostedSignIn } from "@nessa/client/internal"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type { HostedReturn } from "../../devices/adapters/hosted-return"
import { DesktopIconFamilyProvider } from "../../ui/icons"
import { memoryActiveWorkspaceStore } from "../adapters/storage/active-workspace-store"
import {
  createActiveWorkspaceController,
  type ActiveWorkspaceRegistry,
} from "../application/active-workspace"
import type { GatewayRegistryPort } from "../application/gateway-registry"
import { LOCAL_GATEWAY_ID, type GatewaySnapshot } from "../model/gateway-id"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { ActiveWorkspaceProvider } from "./active-workspace-context"
import { JoinOrganizationHost } from "./join-organization-host"
import { WorkspaceSwitcher } from "./workspace-switcher"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root
let container: HTMLDivElement

beforeEach(() => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

const localGateway: GatewaySnapshot = {
  gatewayId: LOCAL_GATEWAY_ID,
  label: "This Mac",
  url: "ws://127.0.0.1:4100/",
  isLocal: true,
  status: "connected",
  updatedAtMs: 1_000,
}

const acmeGateway: GatewaySnapshot = {
  gatewayId: "org-acme",
  label: "Acme Corp",
  url: "wss://acme.example.com/",
  isLocal: false,
  status: "connected",
  updatedAtMs: 1_000,
}

const betaGateway: GatewaySnapshot = {
  gatewayId: "org-beta",
  label: "Beta Labs",
  url: "wss://beta.example.com/",
  isLocal: false,
  status: "auth-refused",
  updatedAtMs: 1_000,
}

function makeRegistry(initial: readonly GatewaySnapshot[]) {
  let list = [...initial]
  const listeners = new Set<(gateways: readonly GatewaySnapshot[]) => void>()
  const add = vi.fn(async (): Promise<GatewaySnapshot> => {
    const added: GatewaySnapshot = {
      gatewayId: "org-gamma",
      label: "gamma.example.com",
      url: "wss://gamma.example.com/",
      isLocal: false,
      status: "connected",
      updatedAtMs: 2_000,
    }
    list = [...list, added]
    for (const listener of listeners) listener(list)
    return added
  })
  const remove = vi.fn(async (gatewayId: string) => {
    list = list.filter((gateway) => gateway.gatewayId !== gatewayId)
    for (const listener of listeners) listener(list)
  })
  const registry: ActiveWorkspaceRegistry & Pick<GatewayRegistryPort, "add"> = {
    list: () => list,
    organizations: () => list.filter((gateway) => !gateway.isLocal),
    subscribe(listener) {
      listeners.add(listener)
      listener(list)
      return () => listeners.delete(listener)
    },
    remove,
    reconnect: vi.fn(),
    add,
  }
  return { registry, add, remove }
}

async function openSwitcherMenu() {
  const trigger = container.querySelector<HTMLButtonElement>("[data-workspace-switcher]")
  if (!trigger) throw new Error("no switcher trigger")
  await act(async () => {
    trigger.focus()
    trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
}

it("[WORKSP-003|test|switch-workspaces] lists Personal and every team with connection labels, switches workspace, and signs out of active org", async () => {
  const { registry, remove } = makeRegistry([localGateway, acmeGateway, betaGateway])
  const store = memoryActiveWorkspaceStore({
    activeWorkspaceId: LOCAL_GATEWAY_ID,
  })
  const controller = createActiveWorkspaceController({ registry, store })

  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <DesktopIconFamilyProvider>
          <ActiveWorkspaceProvider controller={controller}>
            <WorkspaceSwitcher />
          </ActiveWorkspaceProvider>
        </DesktopIconFamilyProvider>
      </ClockProvider>,
    ),
  )

  const trigger = container.querySelector<HTMLButtonElement>("[data-workspace-switcher]")
  expect(trigger?.getAttribute("aria-label")).toBe("Working in Personal")

  await openSwitcherMenu()

  const localItem = document.body.querySelector<HTMLElement>(
    `[data-workspace-option="${LOCAL_GATEWAY_ID}"]`,
  )
  const acmeItem = document.body.querySelector<HTMLElement>(
    '[data-workspace-option="org-acme"]',
  )
  const betaItem = document.body.querySelector<HTMLElement>(
    '[data-workspace-option="org-beta"]',
  )
  expect(localItem?.textContent).toContain("Personal")
  expect(localItem?.textContent).toContain("Connected")
  expect(acmeItem?.textContent).toContain("Acme Corp")
  expect(acmeItem?.textContent).toContain("Connected")
  expect(betaItem?.textContent).toContain("Beta Labs")
  expect(betaItem?.textContent).toContain("Signed out")
  expect(
    document.body.querySelector('[data-workspace-action="sign-out-organization"]'),
  ).toBeNull()

  await act(async () => acmeItem?.click())
  expect(controller.snapshot().activeWorkspaceId).toBe("org-acme")
  expect(
    container
      .querySelector<HTMLButtonElement>("[data-workspace-switcher]")
      ?.getAttribute("aria-label"),
  ).toBe("Working in Acme Corp")

  await openSwitcherMenu()
  const signOutItem = document.body.querySelector<HTMLElement>(
    '[data-workspace-action="sign-out-organization"]',
  )
  expect(signOutItem?.textContent).toContain("Sign out of Acme Corp")
  await act(async () => signOutItem?.click())

  expect(remove).toHaveBeenCalledWith("org-acme")
  expect(controller.snapshot().activeWorkspaceId).toBe(LOCAL_GATEWAY_ID)
  controller.dispose()
})

it("[WORKSP-003|test|reconnects-a-team] offers Reconnect for the team the window works in, only while it is not connected", async () => {
  const { registry } = makeRegistry([
    localGateway,
    { ...acmeGateway, status: "disconnected" },
    betaGateway,
  ])
  const controller = createActiveWorkspaceController({
    registry,
    store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org-acme" }),
  })
  await act(async () =>
    root.render(
      <ActiveWorkspaceProvider controller={controller}>
        <WorkspaceSwitcher />
      </ActiveWorkspaceProvider>,
    ),
  )
  const again = () =>
    document.body.querySelector<HTMLElement>(
      '[data-workspace-action="reconnect-organization"]',
    )
  await openSwitcherMenu()
  expect(again()?.textContent).toBe("Reconnect to Acme Corp")
  await act(async () => again()?.click())
  expect(registry.reconnect).toHaveBeenCalledWith("org-acme")
  await act(async () => controller.switchWorkspace("org-beta"))
  await openSwitcherMenu()
  expect(again()).toBeNull()
  controller.dispose()
})

it("[WORKSP-003|test|goes-with-the-last-team] leaves with the last team and hands focus to the sidebar", async () => {
  const { registry } = makeRegistry([localGateway, acmeGateway])
  const controller = createActiveWorkspaceController({
    registry,
    store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org-acme" }),
  })
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <DesktopIconFamilyProvider>
          <ActiveWorkspaceProvider controller={controller}>
            <WorkspaceSwitcher />
            <div hidden>
              <button type="button">Hidden</button>
            </div>
            <button type="button">Agents</button>
          </ActiveWorkspaceProvider>
        </DesktopIconFamilyProvider>
      </ClockProvider>,
    ),
  )
  await openSwitcherMenu()
  await act(async () =>
    document.body
      .querySelector<HTMLElement>('[data-workspace-action="sign-out-organization"]')
      ?.click(),
  )
  expect(controller.snapshot().activeWorkspaceId).toBe(LOCAL_GATEWAY_ID)
  expect(container.querySelector("[data-workspace-switcher]")).toBeNull()
  await vi.waitFor(() => expect(document.activeElement?.textContent).toBe("Agents"))
  controller.dispose()
})

it("[ORGCARD-004|test|switcher-asks-for-the-dialog] asks for the Join a team dialog from the switcher", async () => {
  const { registry } = makeRegistry([localGateway, acmeGateway])
  const controller = createActiveWorkspaceController({
    registry,
    store: memoryActiveWorkspaceStore(),
  })
  const asked = vi.fn()
  const stop = desktopEventBus.on("join-organization", asked)
  await act(async () =>
    root.render(
      <DesktopIconFamilyProvider>
        <ActiveWorkspaceProvider controller={controller}>
          <WorkspaceSwitcher />
        </ActiveWorkspaceProvider>
      </DesktopIconFamilyProvider>,
    ),
  )
  await openSwitcherMenu()
  await act(async () =>
    document.body
      .querySelector<HTMLElement>('[data-workspace-action="join-organization"]')
      ?.click(),
  )
  expect(asked).toHaveBeenCalledTimes(1)
  stop()
  controller.dispose()
})

it("[ORGCARD-001|test|dialog-is-the-card] opens the Join a team dialog on nessa:join-organization and switches on success", async () => {
  const { registry, add } = makeRegistry([localGateway])
  const store = memoryActiveWorkspaceStore({
    activeWorkspaceId: LOCAL_GATEWAY_ID,
  })
  const controller = createActiveWorkspaceController({ registry, store })

  const signIn = {
    origin: "https://gamma.example.com",
    descriptor: {
      issuer: "https://idp.example.com",
      clientId: "c",
      audience: "c",
      scopes: [],
    },
    verifyRedirect: async () => {},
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

  const hostedReturn = async (): Promise<HostedReturn> => ({
    redirectUri: "http://127.0.0.1:4000/callback",
    wait: async () => "http://127.0.0.1:4000/callback?code=c&state=s",
    cancel: vi.fn(),
  })

  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <DesktopIconFamilyProvider>
          <ActiveWorkspaceProvider controller={controller}>
            <WorkspaceSwitcher />
            <JoinOrganizationHost
              registry={registry as unknown as GatewayRegistryPort}
              hostedReturn={hostedReturn}
              openInBrowser={vi.fn()}
            />
          </ActiveWorkspaceProvider>
        </DesktopIconFamilyProvider>
      </ClockProvider>,
    ),
  )

  expect(container.querySelector("[data-workspace-switcher]")).toBeNull()
  await act(async () => {
    desktopEventBus.emit("join-organization", {})
  })

  const input = await vi.waitFor(() => {
    const found = document.body.querySelector<HTMLInputElement>(
      "[data-organization-address]",
    )
    if (!found) throw new Error("no address input")
    return found
  })
  const dialog = document.body.querySelector('[role="dialog"]')
  expect(
    document.getElementById(dialog?.getAttribute("aria-labelledby") ?? "")?.textContent,
  ).toBe("Join a team")
  expect(dialog?.querySelector('[data-slot="dialog-header"]')?.className).toContain(
    "sr-only",
  )
  expect(dialog?.querySelector(".organization-card-art svg")).not.toBeNull()
  expect(dialog?.querySelector('[data-organization-action="back"]')).toBeNull()
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, "https://gamma.example.com/join?token=tok")
    input?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () =>
    document.body
      .querySelector('[data-devices-page="add-organization"] form')
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
  )
  await act(async () =>
    document.body
      .querySelector<HTMLButtonElement>('[data-organization-action="sign-in"]')
      ?.click(),
  )

  expect(add).toHaveBeenCalledTimes(1)
  expect(container.querySelector("[data-workspace-switcher]")).not.toBeNull()
  expect(controller.snapshot().activeWorkspaceId).toBe("org-gamma")
  expect(document.body.querySelector("[data-organization-address]")).toBeNull()
  controller.dispose()
})
