// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import type { TerminalSource } from "../../application/ports"
import {
  TERMINAL_OPEN_FAILED_TITLE,
  TerminalOpenError,
  terminalOpenFailureWords,
  type TerminalEntry,
} from "../../model/terminal"
import { createToasts, ToastsProvider, type Failure } from "../../../toasts"
import { CommandTerminal } from "./command-terminal"
import { TerminalSourceProvider } from "./terminal-source"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

afterEach(() => {
  document.body.replaceChildren()
})

const entry = (id: string): TerminalEntry => ({
  id,
  title: "zsh",
  kind: "shell",
  channelId: "here",
  requestId: "r",
  folder: "/tmp",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1,
  state: "running",
})

function fakeSource(open: () => Promise<TerminalEntry>) {
  const typed: string[] = []
  const closed: string[] = []
  const source: TerminalSource = {
    follow: () => () => {},
    open,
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
  return { source, typed, closed }
}

const raised: Failure[] = []
const toasts = createToasts({ now: () => 0, after: () => () => {} })
toasts.subscribe((state) => {
  raised.length = 0
  raised.push(...state.toasts)
})

async function mount(source: TerminalSource, onClosed = () => {}) {
  const host = document.createElement("div")
  document.body.append(host)
  const root: Root = createRoot(host)
  await act(async () =>
    root.render(
      <ToastsProvider toasts={toasts}>
        <TerminalSourceProvider source={source}>
          <CommandTerminal command="ssh gpu" label="Sign in" onClosed={onClosed} />
        </TerminalSourceProvider>
      </ToastsProvider>,
    ),
  )
  return { host, root }
}

const start = async (host: HTMLElement) => {
  await act(async () =>
    host.querySelector<HTMLElement>("[data-command-terminal-start]")?.click(),
  )
  await act(async () => {})
}

const peek = () => document.querySelector<HTMLElement>("[data-command-terminal-peek]")

it("[TOAST-004|test|terminal-does-not-open] a terminal that does not open raises a failure toast and calls nothing back", async () => {
  let calledBack = 0
  const fake = fakeSource(async () => {
    throw new TerminalOpenError("limit")
  })
  const { host, root } = await mount(fake.source, () => (calledBack += 1))
  await start(host)
  expect(raised).toMatchObject([
    {
      key: "command-terminal:ssh gpu",
      title: TERMINAL_OPEN_FAILED_TITLE,
      body: terminalOpenFailureWords.limit,
    },
  ])
  expect(host.textContent).not.toContain("Too many terminals")
  expect(peek()).toBeNull()
  expect(calledBack).toBe(0)
  await act(async () => root.unmount())
})

it("[TOAST-004|test|terminal-opens-later] a terminal that opens on a later press closes the card its failure raised", async () => {
  let tries = 0
  const fake = fakeSource(async () => {
    tries += 1
    if (tries === 1) throw new TerminalOpenError("limit")
    return entry("t_2")
  })
  const { host, root } = await mount(fake.source)
  await start(host)
  expect(raised).toHaveLength(1)
  await start(host)
  expect(peek()).not.toBeNull()
  expect(raised).toEqual([])
  await act(async () => root.unmount())
})

it("a terminal that opens after the pill is gone is closed, not shown", async () => {
  let answer: (value: TerminalEntry) => void = () => {}
  const fake = fakeSource(
    () =>
      new Promise<TerminalEntry>((resolve) => {
        answer = resolve
      }),
  )
  const { host, root } = await mount(fake.source)
  await start(host)
  await act(async () => root.unmount())
  await act(async () => answer(entry("t_late")))
  expect(fake.closed).toEqual(["t_late"])
  expect(fake.typed).toEqual([])
})

it("leaving the page with the peek open ends its shell once", async () => {
  const fake = fakeSource(async () => entry("t_1"))
  const { host, root } = await mount(fake.source)
  await start(host)
  expect(peek()).not.toBeNull()
  expect(fake.typed).toEqual(["ssh gpu\r"])
  await act(async () => root.unmount())
  expect(fake.closed).toEqual(["t_1"])
})

it("closing the peek ends its shell once and calls back once", async () => {
  let calledBack = 0
  const fake = fakeSource(async () => entry("t_1"))
  const { host, root } = await mount(fake.source, () => (calledBack += 1))
  await start(host)
  await act(async () => {
    peek()?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  expect(peek()).toBeNull()
  await act(async () => root.unmount())
  expect(fake.closed).toEqual(["t_1"])
  expect(calledBack).toBe(1)
})
