// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { ClipboardProvider } from "../../../conversation"
import { SshHostsProvider } from "../../settings/ui/settings-wiring"
import type {
  SshHostButton,
  SshHostRow,
  SshHostsController,
  SshHostsView,
} from "../../workspace"
import type { DevicesGateway } from "../adapters/devices-gateway"
import type { TerminalSource } from "../../workspace/application/ports"
import { TerminalSourceProvider } from "../../workspace/ui/terminals/terminal-source"
import { DevicesProvider } from "./devices-context"
import DevicesView from "./devices-view"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

beforeEach(() => {
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
})

const advanced = () =>
  localStorage.setItem(
    "nessa.desktop.app-mode",
    JSON.stringify({ mode: "advanced", picks: {} }),
  )

afterEach(() => {
  localStorage.removeItem("nessa.desktop.app-mode")
  document.body.replaceChildren()
})

const gateway: DevicesGateway = {
  pollMs: 60_000,
  list: async () => ({ ok: true, value: {} }),
  cloud: async () => ({ ok: true, value: "disconnected" }),
  linked: async () => ({ ok: true, value: [] }),
  introduced: async () => ({ ok: true, value: [] }),
  allow: async () => ({ ok: false, failure: { kind: "unanswered" } }),
  decline: async () => ({ ok: false, failure: { kind: "unanswered" } }),
  onWaiting: () => () => {},
}

const box: SshHostRow = {
  alias: "box",
  added: true,
  state: "connected",
  said: "Connected",
  resolves: "10.0.0.7",
  version: "0.2.1",
  gatewayId: "gw-box",
  detail: "",
  buttons: ["update", "open", "remove"],
  updateTo: "0.2.2",
}
const gpu: SshHostRow = {
  alias: "gpu",
  added: true,
  state: "needsAuth",
  said: "Needs sign-in",
  version: "0.2.2",
  gatewayId: "gw-gpu",
  detail: "",
  command: "ssh gpu",
  buttons: ["retry", "remove"],
}
const pi: SshHostRow = {
  alias: "pi",
  added: false,
  state: "notAdded",
  said: "Not added",
  resolves: "pi.local",
  detail: "",
  buttons: ["add"],
}

function controller(rows: readonly SshHostRow[]) {
  let view: SshHostsView = { listed: true, rows }
  const listeners = new Set<(next: SshHostsView) => void>()
  const pressed: [SshHostButton, string][] = []
  const hosts: SshHostsController = {
    sync: vi.fn(async () => {}),
    list: vi.fn(async () => {}),
    view: () => view,
    subscribe(listener) {
      listeners.add(listener)
      listener(view)
      return () => listeners.delete(listener)
    },
    press: async (button, alias) => {
      pressed.push([button, alias])
    },
    dispose() {},
  }
  const show = (next: readonly SshHostRow[]) => {
    view = { listed: true, rows: next }
    listeners.forEach((listener) => listener(view))
  }
  return { hosts, pressed, show }
}

async function mount(
  hosts?: SshHostsController,
  outside: { terminals?: TerminalSource; copy?: (text: string) => Promise<void> } = {},
): Promise<{ host: HTMLElement; root: Root }> {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000_000} elapsed={() => 1_000_000}>
        <ClipboardProvider write={outside.copy ?? (async () => {})}>
          <TerminalSourceProvider source={outside.terminals}>
            <SshHostsProvider hosts={hosts}>
              <DevicesProvider gateway={gateway}>
                <DevicesView />
              </DevicesProvider>
            </SshHostsProvider>
          </TerminalSourceProvider>
        </ClipboardProvider>
      </ClockProvider>,
    ),
  )
  await act(async () => {})
  return { host, root }
}

const click = async (host: HTMLElement, selector: string) => {
  const target = host.querySelector<HTMLElement>(selector)
  expect(target, selector).not.toBeNull()
  await act(async () => target?.click())
}

it("shows each added SSH host as a device, and not the ones only in ~/.ssh/config", async () => {
  const { hosts } = controller([box, gpu, pi])
  const { host, root } = await mount(hosts)
  const tiles = [...host.querySelectorAll("[data-devices-ssh-host]")]
  expect(tiles.map((tile) => tile.getAttribute("data-devices-ssh-host"))).toEqual([
    "box",
    "gpu",
  ])
  expect(tiles[0]?.textContent).toContain("Connected")
  expect(tiles[0]?.textContent).toContain("SSH host · Nessa 0.2.1")
  expect(tiles[1]?.textContent).toContain("Needs sign-in")
  expect(hosts.sync).toHaveBeenCalled()
  expect(hosts.list).not.toHaveBeenCalled()
  await act(async () => root.unmount())
})

it("opens a host's page, where its actions go to the one SSH hosts controller", async () => {
  const { hosts, pressed, show } = controller([box, gpu])
  const { host, root } = await mount(hosts)
  await click(host, '[data-devices-ssh-host="box"]')
  expect(host.querySelector('[data-ssh-host-page="box"]')).not.toBeNull()
  expect(host.textContent).toContain("10.0.0.7")
  await click(host, '[data-ssh-host-action="open"]')
  await click(host, '[data-ssh-host-action="update"]')
  await click(host, '[data-ssh-host-action="remove"]')
  expect(pressed).toEqual([
    ["open", "box"],
    ["update", "box"],
    ["remove", "box"],
  ])
  await act(async () =>
    show([
      { ...box, state: "busy", said: "Removing…", busy: "remove", buttons: [] },
      gpu,
    ]),
  )
  expect(host.querySelector('[data-ssh-host-page="box"]')).not.toBeNull()
  expect(host.textContent).toContain("Removing…")
  await act(async () => show([{ ...pi, alias: "box" }, gpu]))
  expect(host.querySelector('[data-devices-page="list"]')).not.toBeNull()
  expect(host.querySelector('[data-devices-ssh-host="box"]')).toBeNull()
  await act(async () => root.unmount())
})

it("a host that needs sign-in says the command and offers Retry first", async () => {
  const { hosts, pressed } = controller([gpu])
  const { host, root } = await mount(hosts)
  await click(host, '[data-devices-ssh-host="gpu"]')
  expect(host.querySelector("[data-ssh-host-sign-in] code")?.textContent).toBe("ssh gpu")
  await click(host, ".devices-detail-action")
  expect(pressed).toEqual([["retry", "gpu"]])
  await act(async () => root.unmount())
})

it("a host that needs sign-in runs its ssh command in a terminal peek, and retries when it closes", async () => {
  const { hosts, pressed } = controller([{ ...gpu, afterSignIn: "retry" }])
  const opened: unknown[] = []
  const typed: string[] = []
  const closed: string[] = []
  const terminals: TerminalSource = {
    follow: () => () => {},
    open: async (request) => {
      opened.push(request)
      return {
        id: "t_1",
        title: "zsh",
        kind: "shell",
        channelId: "here",
        requestId: "r",
        folder: "/tmp",
        shell: "/bin/zsh",
        runsOn: "here",
        startedAtMs: 1,
        state: "running",
      }
    },
    view: () =>
      ({
        subscribe: () => () => {},
        fit: () => {},
        focus: () => {},
        input: () => {},
        history: () => {},
        release: () => {},
      }) as unknown as ReturnType<TerminalSource["view"]>,
    input: (_id, bytes) => {
      typed.push(new TextDecoder().decode(bytes))
    },
    close: async (terminalId) => {
      closed.push(terminalId)
    },
    rename: async () => {},
  }
  const { host, root } = await mount(hosts, { terminals })
  await click(host, '[data-devices-ssh-host="gpu"]')
  await click(host, "[data-command-terminal-start]")
  await act(async () => {})
  expect(opened).toEqual([{ kind: "shell" }])
  expect(typed).toEqual(["ssh gpu\r"])
  const peek = document.querySelector<HTMLElement>('[data-command-terminal-peek="t_1"]')
  expect(peek).not.toBeNull()
  await act(async () => {
    peek?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  expect(closed).toEqual(["t_1"])
  expect(pressed).toEqual([["retry", "gpu"]])
  await act(async () => root.unmount())
})

it("Add an SSH host signs in to a host that needs it, then adds it", async () => {
  advanced()
  const { hosts, pressed } = controller([
    {
      ...pi,
      command: "ssh pi",
      afterSignIn: "add",
      failed: "Could not add: needs interactive sign-in",
      failedWord: "Needs sign-in",
    },
  ])
  const terminals: TerminalSource = {
    follow: () => () => {},
    open: async () => ({
      id: "t_2",
      title: "zsh",
      kind: "shell",
      channelId: "here",
      requestId: "r",
      folder: "/tmp",
      shell: "/bin/zsh",
      runsOn: "here",
      startedAtMs: 1,
      state: "running",
    }),
    view: () =>
      ({
        subscribe: () => () => {},
        fit: () => {},
        focus: () => {},
        input: () => {},
        history: () => {},
        release: () => {},
      }) as unknown as ReturnType<TerminalSource["view"]>,
    input: () => {},
    close: async () => {},
    rename: async () => {},
  }
  const { host, root } = await mount(hosts, { terminals })
  await click(host, '[data-devices-action="add"]')
  await click(host, '[data-devices-add="ssh"]')
  await click(host, '[data-ssh-host-sign-in="pi"] [data-command-terminal-start]')
  await act(async () => {})
  await act(async () => {
    document
      .querySelector("[data-command-terminal-peek]")
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  expect(pressed).toEqual([["add", "pi"]])
  await act(async () => root.unmount())
})

it("a failed try says it in a word and copies the whole detail", async () => {
  advanced()
  const failed = "Could not add: the host has glibc 2.26; the bundle needs 2.28 or newer"
  const { hosts } = controller([{ ...pi, failed, failedWord: "Not supported" }])
  const copied: string[] = []
  const { host, root } = await mount(hosts, {
    copy: async (text) => {
      copied.push(text)
    },
  })
  await click(host, '[data-devices-action="add"]')
  await click(host, '[data-devices-add="ssh"]')
  const said = host.querySelector('[data-ssh-host-failed="pi"]')
  expect(said?.querySelector(".desktop-error-note-said")?.textContent).toBe(
    "Not supported",
  )
  await click(host, '[data-ssh-host-failed="pi"] [data-error-copy]')
  expect(copied).toEqual([failed])
  await act(async () => root.unmount())
})

it("Add device › SSH host lists hosts not added yet and opens the one just added", async () => {
  advanced()
  const { hosts, pressed, show } = controller([box, pi])
  const { host, root } = await mount(hosts)
  await click(host, '[data-devices-action="add"]')
  await click(host, '[data-devices-add="ssh"]')
  expect(
    [...host.querySelectorAll("[data-ssh-host]")].map((row) =>
      row.getAttribute("data-ssh-host"),
    ),
  ).toEqual(["pi"])
  await click(host, '[data-ssh-host="pi"] [data-ssh-host-action="add"]')
  expect(pressed).toEqual([["add", "pi"]])
  await act(async () =>
    show([
      box,
      { ...pi, state: "busy", said: "Installing Nessa…", busy: "add", buttons: [] },
    ]),
  )
  expect(host.querySelector('[data-ssh-host="pi"]')?.textContent).toContain(
    "Installing Nessa…",
  )
  await act(async () =>
    show([
      box,
      {
        ...pi,
        added: true,
        state: "connecting",
        gatewayId: "gw-pi",
        buttons: ["remove"],
      },
    ]),
  )
  expect(host.querySelector('[data-ssh-host-page="pi"]')).not.toBeNull()
  await act(async () => root.unmount())
})

it("adds SSH hosts only in Advanced, while added ones still show as devices", async () => {
  const { hosts } = controller([box, pi])
  const { host, root } = await mount(hosts)
  expect(host.querySelector('[data-devices-ssh-host="box"]')).not.toBeNull()
  await click(host, '[data-devices-action="add"]')
  expect(host.querySelector('[data-devices-add="ssh"]')).toBeNull()
  await act(async () => root.unmount())
})

it("Remove returns to the list for a host Nessa knows only by its registration", async () => {
  const { hosts, show } = controller([box])
  const { host, root } = await mount(hosts)
  await click(host, '[data-devices-ssh-host="box"]')
  await click(host, '[data-ssh-host-action="remove"]')
  await act(async () => show([]))
  expect(host.querySelector('[data-devices-page="list"]')).not.toBeNull()
  await act(async () => root.unmount())
})

it("offers no SSH host where this window cannot run ssh", async () => {
  advanced()
  const { host, root } = await mount(undefined)
  await click(host, '[data-devices-action="add"]')
  expect(host.querySelector('[data-devices-add="ssh"]')).toBeNull()
  await act(async () => root.unmount())
})
