// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import type { GrantStatus, GuideView, Permission } from "../../../host"
import type { GrantPort } from "../model/grant-port"
import { PermissionGrantRows } from "./permission-grant-rows"
import { PermissionGrantsProvider } from "./permission-grants-context"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

class FakeGrants implements GrantPort {
  readonly opened: Permission[] = []
  private handler: ((view: GuideView | null) => void) | null = null
  constructor(public statuses: Partial<Record<Permission, GrantStatus>>) {}
  status(permission: Permission) {
    return Promise.resolve(this.statuses[permission] ?? "not-applicable")
  }
  open(permission: Permission) {
    this.opened.push(permission)
    const status: GrantStatus = this.statuses[permission] ?? "not-applicable"
    return Promise.resolve({ status, attempt: null })
  }
  close() {
    return Promise.resolve()
  }
  onView(handler: (view: GuideView | null) => void) {
    this.handler = handler
    return Promise.resolve(() => (this.handler = null))
  }
  show(view: GuideView | null) {
    this.handler?.(view)
  }
}

function rows(needed: readonly Permission[], grants: GrantPort) {
  return (
    <PermissionGrantsProvider value={{ offered: needed, grants }}>
      <PermissionGrantRows />
    </PermissionGrantsProvider>
  )
}

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)))

const grantedView: GuideView = {
  attempt: 1,
  permission: "screen-recording",
  stage: "granted",
  target: "hidden",
  card: null,
  targetArea: null,
}

describe("PermissionGrantRows", () => {
  it("shows nothing where the host wires no grants, as off macOS", async () => {
    act(() => root.render(<PermissionGrantRows />))
    await settle()
    expect(host.textContent).toBe("")
  })

  it("shows nothing while no feature needs a permission", async () => {
    const grants = new FakeGrants({ "screen-recording": "not-granted" })
    act(() => root.render(rows([], grants)))
    await settle()
    expect(host.textContent).toBe("")
  })

  it("shows nothing off macOS", async () => {
    const grants = new FakeGrants({})
    act(() => root.render(rows(["accessibility"], grants)))
    await settle()
    expect(host.textContent).toBe("")
  })

  it("offers Allow for a needed permission and opens the guide", async () => {
    const grants = new FakeGrants({ "screen-recording": "not-granted" })
    act(() => root.render(rows(["screen-recording"], grants)))
    await settle()
    expect(host.textContent).toContain("Screen & System Audio Recording")
    expect(host.textContent).toContain("Not allowed")
    const allow = [...host.querySelectorAll("button")].find(
      (b) => b.textContent === "Allow…",
    )
    act(() => allow?.click())
    await settle()
    expect(grants.opened).toEqual(["screen-recording"])
  })

  it("rereads the status once the guide sees the grant", async () => {
    const grants = new FakeGrants({ "screen-recording": "not-granted" })
    act(() => root.render(rows(["screen-recording"], grants)))
    await settle()
    grants.statuses = { "screen-recording": "granted" }
    act(() => grants.show(grantedView))
    await settle()
    expect(host.textContent).toContain("Allowed")
    expect(host.querySelector("button")).toBeNull()
  })
})
