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
import { ActiveWorkspaceProvider } from "./active-workspace-context"
import { WorkspaceFirstLaunch } from "./workspace-first-launch"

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

const localGateway: GatewaySnapshot = {
  gatewayId: LOCAL_GATEWAY_ID,
  label: "This Mac",
  url: "ws://127.0.0.1:4100/",
  isLocal: true,
  status: "connected",
  updatedAtMs: 1_000,
}

function makeRegistry(initial: readonly GatewaySnapshot[] = [localGateway]) {
  let list = [...initial]
  const listeners = new Set<(gateways: readonly GatewaySnapshot[]) => void>()
  const add = vi.fn(async (): Promise<GatewaySnapshot> => {
    const added: GatewaySnapshot = {
      gatewayId: "org-acme",
      label: "team.example.com",
      url: "wss://team.example.com/",
      isLocal: false,
      status: "connected",
      updatedAtMs: 2_000,
    }
    list = [...list, added]
    for (const listener of listeners) listener(list)
    return added
  })
  const registry: ActiveWorkspaceRegistry & Pick<GatewayRegistryPort, "add"> = {
    list: () => list,
    organizations: () => list.filter((gateway) => !gateway.isLocal),
    subscribe(listener) {
      listeners.add(listener)
      listener(list)
      return () => listeners.delete(listener)
    },
    remove: async (gatewayId) => {
      list = list.filter((gateway) => gateway.gatewayId !== gatewayId)
      for (const listener of listeners) listener(list)
    },
    add,
  }
  return { registry, add }
}

it("chooses the local workspace and dismisses the cover when Work on this Mac is clicked", async () => {
  const { registry } = makeRegistry()
  const store = memoryActiveWorkspaceStore()
  const controller = createActiveWorkspaceController({ registry, store })

  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
        <DesktopIconFamilyProvider>
          <ActiveWorkspaceProvider controller={controller}>
            <WorkspaceFirstLaunch />
          </ActiveWorkspaceProvider>
        </DesktopIconFamilyProvider>
      </ClockProvider>,
    ),
  )

  const cover = container.querySelector('[data-cover="workspace-first-launch"]')
  expect(cover).not.toBeNull()
  expect(cover?.getAttribute("data-workspace-first-launch")).toBe("choose")

  const localButton = container.querySelector<HTMLButtonElement>(
    '[data-first-launch-choice="local"]',
  )
  expect(localButton).not.toBeNull()
  await act(async () => localButton?.click())

  expect(controller.snapshot().chosen).toBe(true)
  expect(controller.snapshot().activeWorkspaceId).toBe(LOCAL_GATEWAY_ID)
  expect(container.querySelector('[data-cover="workspace-first-launch"]')).toBeNull()
  controller.dispose()
})

it("[ORGCARD-001|test|first-launch-back-returns-to-the-choice] transitions to AddOrganization, supports Back, and switches to the joined org on success", async () => {
  const { registry, add } = makeRegistry()
  const store = memoryActiveWorkspaceStore()
  const controller = createActiveWorkspaceController({ registry, store })

  const signIn = {
    origin: "https://team.example.com",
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
            <WorkspaceFirstLaunch
              registry={registry as unknown as GatewayRegistryPort}
              hostedReturn={hostedReturn}
              openInBrowser={vi.fn()}
            />
          </ActiveWorkspaceProvider>
        </DesktopIconFamilyProvider>
      </ClockProvider>,
    ),
  )

  const orgButton = container.querySelector<HTMLButtonElement>(
    '[data-first-launch-choice="organization"]',
  )
  await act(async () => orgButton?.click())
  expect(
    container
      .querySelector('[data-cover="workspace-first-launch"]')
      ?.getAttribute("data-workspace-first-launch"),
  ).toBe("join")

  const backButton = await vi.waitFor(() => {
    const found = container.querySelector<HTMLButtonElement>(
      '[data-organization-action="back"]',
    )
    if (!found) throw new Error("no back chevron")
    return found
  })
  await act(async () => backButton.click())
  expect(
    container
      .querySelector('[data-cover="workspace-first-launch"]')
      ?.getAttribute("data-workspace-first-launch"),
  ).toBe("choose")

  await act(async () =>
    container
      .querySelector<HTMLButtonElement>('[data-first-launch-choice="organization"]')
      ?.click(),
  )
  const input = await vi.waitFor(() => {
    const found = container.querySelector<HTMLInputElement>("[data-organization-address]")
    if (!found) throw new Error("no address input")
    return found
  })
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
  await act(async () =>
    container
      .querySelector<HTMLButtonElement>('[data-organization-action="sign-in"]')
      ?.click(),
  )

  expect(add).toHaveBeenCalledTimes(1)
  expect(controller.snapshot().chosen).toBe(true)
  expect(controller.snapshot().activeWorkspaceId).toBe("org-acme")
  expect(container.querySelector('[data-cover="workspace-first-launch"]')).toBeNull()
  controller.dispose()
})
