// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { SshHostsController, SshHostsView } from "../../workspace"
import { SshHostsGroup } from "./ssh-hosts-group"
import { SshHostsProvider } from "./settings-wiring"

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
  localStorage.removeItem("nessa.desktop.app-mode")
})

const shown: SshHostsView = {
  listed: true,
  rows: [
    {
      alias: "build-box",
      added: true,
      state: "connected",
      said: "Connected",
      gatewayId: "gw-build",
      detail: "10.0.0.7 · Connected · Nessa 0.2.1, 0.2.2 is out",
      buttons: ["update", "open", "remove"],
      updateTo: "0.2.2",
    },
    {
      alias: "gpu",
      added: true,
      state: "needsAuth",
      said: "Needs sign-in",
      gatewayId: "gw-gpu",
      detail: "gpu.internal · Needs you to sign in",
      command: "ssh gpu",
      buttons: ["retry", "remove"],
    },
    {
      alias: "pi",
      added: false,
      state: "notAdded",
      said: "Not added",
      detail: "pi.local",
      buttons: ["add"],
    },
  ],
}

function controller(view: SshHostsView = shown) {
  return {
    sync: vi.fn(async () => {}),
    list: vi.fn(async () => {}),
    view: () => view,
    subscribe: (listener: (next: SshHostsView) => void) => {
      listener(view)
      return () => {}
    },
    press: vi.fn(async () => {}),
    dispose: () => {},
  } satisfies SshHostsController
}

function draw(hosts: SshHostsController) {
  act(() =>
    root.render(
      <SshHostsProvider hosts={hosts}>
        <SshHostsGroup />
      </SshHostsProvider>,
    ),
  )
}

describe("SSH hosts in Settings › Gateways", () => {
  it("is not there in Simple mode, and reads nothing", () => {
    const hosts = controller()
    draw(hosts)
    expect(host.querySelector("[data-ssh-host]")).toBeNull()
    expect(hosts.list).not.toHaveBeenCalled()
  })

  it("lists each host with icon buttons named for what they do, in Advanced mode", async () => {
    localStorage.setItem(
      "nessa.desktop.app-mode",
      JSON.stringify({ mode: "advanced", picks: {} }),
    )
    const hosts = controller()
    draw(hosts)
    expect(hosts.sync).toHaveBeenCalled()
    expect(hosts.list).toHaveBeenCalled()
    const names = (alias: string) =>
      Array.from(
        host.querySelectorAll(`[data-ssh-host="${alias}"] [data-ssh-host-action]`),
        (button) => button.getAttribute("aria-label"),
      )
    expect(names("build-box")).toEqual(["Update to 0.2.2", "Open in browser", "Remove"])
    expect(names("gpu")).toEqual(["Retry", "Remove"])
    expect(names("pi")).toEqual(["Add"])
    expect(host.querySelector('[data-ssh-host="gpu"] code')?.textContent).toBe("ssh gpu")
    expect(
      host.querySelector('[data-ssh-host="pi"] .settings-row-glyph[data-quiet]'),
    ).not.toBeNull()
    await act(async () =>
      host
        .querySelector<HTMLButtonElement>(
          '[data-ssh-host="pi"] [data-ssh-host-action="add"]',
        )
        ?.click(),
    )
    expect(hosts.press).toHaveBeenCalledWith("add", "pi")
  })

  it("says how to get a host listed when the config names none", () => {
    localStorage.setItem(
      "nessa.desktop.app-mode",
      JSON.stringify({ mode: "advanced", picks: {} }),
    )
    draw(controller({ listed: true, rows: [] }))
    expect(host.textContent).toContain("No hosts in your ~/.ssh/config")
  })
})
