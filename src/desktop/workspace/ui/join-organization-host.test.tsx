// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { memoryActiveWorkspaceStore } from "../adapters/storage/active-workspace-store"
import {
  createActiveWorkspaceController,
  type ActiveWorkspaceRegistry,
} from "../application/active-workspace"
import type { GatewayRegistryPort } from "../application/gateway-registry"
import { LOCAL_GATEWAY_ID } from "../model/gateway-id"
import { ActiveWorkspaceProvider } from "./active-workspace-context"
import { JoinOrganizationHost, openJoinOrganization } from "./join-organization-host"

vi.mock("../../devices", async (original) => ({
  ...(await original<typeof import("../../devices")>()),
  loadAddOrganization: () => Promise.reject(new Error("the card did not arrive")),
}))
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
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

it("[ORGCARD-004|test|a-failed-card-can-be-closed] keeps the window when the card fails to load", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {})
  const registry: ActiveWorkspaceRegistry = {
    list: () => [],
    organizations: () => [],
    subscribe: () => () => {},
    reconnect: () => {},
    remove: async () => {},
  }
  const controller = createActiveWorkspaceController({
    registry,
    store: memoryActiveWorkspaceStore({
      activeWorkspaceId: LOCAL_GATEWAY_ID,
    }),
  })
  await act(async () =>
    root.render(
      <ActiveWorkspaceProvider controller={controller}>
        <p data-rest-of-window="">Still here</p>
        <JoinOrganizationHost registry={registry as unknown as GatewayRegistryPort} />
      </ActiveWorkspaceProvider>,
    ),
  )

  await act(async () => openJoinOrganization())
  const failure = await vi.waitFor(() => {
    const found = container.querySelector<HTMLElement>('[data-surface-load="failed"]')
    if (!found) throw new Error("no failure shown")
    return found
  })
  expect(container.querySelector("[data-rest-of-window]")).not.toBeNull()

  const close = [...failure.querySelectorAll("button")].find(
    (button) => button.textContent === "Close",
  )
  await act(async () => close?.click())
  expect(container.querySelector('[role="alert"]')).toBeNull()
  expect(container.querySelector("[data-rest-of-window]")).not.toBeNull()
  controller.dispose()
})
