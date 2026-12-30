// @vitest-environment jsdom
import { bidiControls, spoken } from "../../../../conversation"
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { ApprovalChoice, ApprovalOption } from "../../model/transcript"
import { ApprovalActions, ApprovalCommand, approvalReason } from "./approval-request"

const offered: readonly ApprovalOption[] = [
  { id: "deny", label: "Deny", choice: "deny" },
  { id: "always", label: "Always allow", choice: "always" },
  { id: "once", label: "Allow once", choice: "once" },
]

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => host.remove())

it("isolates an app's names in its reason, and its tool at the start of the command, leaving the message", async () => {
  const server = "evil\u202Egnp.exe"
  const tool = "c\u2069\u202Bd"
  const reason = `The ${tool} app on ${server} asks to send a message as you`
  expect(spoken(approvalReason({ origin: { kind: "app", server, tool }, reason }))).toBe(
    "The \u2068c\uFFFD\uFFFDd\u2069 app on \u2068evil\uFFFDgnp.exe\u2069 asks to send a message as you",
  )
  expect(
    spoken(
      approvalReason({
        origin: { kind: "app", server: "ab", tool: "a" },
        reason: "run ab",
      }),
    ),
  ).toBe("run \u2068ab\u2069")
  expect(
    spoken(approvalReason({ origin: { kind: "agent" }, reason: "Runs the tests." })),
  ).toBe("Runs the tests.")
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ApprovalCommand command={`${tool} {"text":"keep \u202E this"}`} name={tool} />,
    ),
  )
  expect(host.querySelector("bdi")?.textContent).toBe("c\uFFFD\uFFFDd")
  expect(host.querySelector(".workspace-approval-command")?.textContent).toContain(
    '{"text":"keep \u202E this"}',
  )
  await act(async () => root.unmount())
})

it("keeps each word of the command whole, breaking only at its spaces", async () => {
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ApprovalCommand command="cargo run -p nessa-gateway --  --simulate-clients 200" />,
    ),
  )
  const words = [...host.querySelectorAll(".workspace-approval-word")].map(
    (word) => word.textContent,
  )
  expect(words).toEqual([
    "cargo",
    "run",
    "-p",
    "nessa-gateway",
    "--",
    "--simulate-clients",
    "200",
  ])
  const block = host.querySelector(".workspace-approval-command")
  expect(block?.textContent).toBe(
    "$ cargo run -p nessa-gateway --  --simulate-clients 200",
  )
  expect(
    host.querySelector(".workspace-approval-prompt")?.getAttribute("aria-hidden"),
  ).toBe("true")
  await act(async () => root.unmount())
})

it("keeps an operator that ends a step with the word before it, never alone on a line", async () => {
  const root = createRoot(host)
  const command =
    "curl -s https://example.com/a/very/long/path |\n  head -c 200 && echo done"
  await act(async () => root.render(<ApprovalCommand command={command} />))
  const words = [...host.querySelectorAll(".workspace-approval-word")].map(
    (word) => word.textContent,
  )
  expect(words).toEqual([
    "curl",
    "-s",
    "https://example.com/a/very/long/path |\n",
    "head",
    "-c",
    "200 &&",
    "echo",
    "done",
  ])
  expect(host.querySelector(".workspace-approval-command")?.textContent).toBe(
    `$ ${command}`,
  )
  await act(async () => root.unmount())
})

const byName = (name: string) =>
  [...host.querySelectorAll<HTMLButtonElement>("button")].find(
    (button) => (button.getAttribute("aria-label") ?? button.textContent) === name,
  )

it("offers every answer the review carries, each giving its own", async () => {
  const given: ApprovalChoice[] = []
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ApprovalActions
        options={offered}
        disabled={false}
        onAnswer={(option) => given.push(option.choice)}
      />,
    ),
  )
  for (const name of ["Deny", "Always allow", "Allow once"]) byName(name)?.click()
  expect(given).toEqual(["deny", "always", "once"])
  expect(byName("More Ways to Allow")).toBeUndefined()
  await act(async () => root.unmount())
})

it("[LASTING-007|test|the-choice-says-what-it-covers] names what an always covers on its button", async () => {
  const root = createRoot(host)
  const label = "Always allow reading in Documents"
  const review = offered.map((option) =>
    option.choice === "always" ? { ...option, label } : option,
  )
  for (const compact of [false, true]) {
    const options = compact ? review.filter(({ choice }) => choice !== "once") : review
    await act(async () =>
      root.render(
        <ApprovalActions
          compact={compact}
          options={options}
          disabled={false}
          onAnswer={() => {}}
        />,
      ),
    )
    expect(byName(label)).toBeDefined()
  }
  await act(async () => root.unmount())
})

it("offers only the answers the review carries, named by what they do, its words as tips (#444)", async () => {
  const given: ApprovalChoice[] = []
  const root = createRoot(host)
  const review: readonly ApprovalOption[] = [
    { id: "opt-b", label: "Nope", choice: "deny" },
    { id: "opt-a", label: "Sure", choice: "once" },
  ]
  await act(async () =>
    root.render(
      <ApprovalActions
        options={review}
        disabled={false}
        onAnswer={(option) => given.push(option.choice)}
      />,
    ),
  )
  expect(byName("Always allow")).toBeUndefined()
  expect(byName("More Ways to Allow")).toBeUndefined()
  expect(byName("More answers")).toBeUndefined()
  expect(byName("Deny")?.title).toBe("Nope")
  expect(byName("Allow once")?.title).toBe("Sure")
  for (const name of ["Deny", "Allow once"]) byName(name)?.click()
  expect(given).toEqual(["deny", "once"])
  await act(async () => root.unmount())
})

it("draws the first of two answers that allow the same way, the other in the menu beside Deny", async () => {
  const given: string[] = []
  const root = createRoot(host)
  const review: readonly ApprovalOption[] = [
    { id: "ship", label: "Ship it", choice: "once" },
    { id: "run", label: "Run it", choice: "once" },
  ]
  await act(async () =>
    root.render(
      <ApprovalActions
        options={review}
        disabled={false}
        onAnswer={(option) => given.push(option.id)}
      />,
    ),
  )
  byName("Allow once")?.click()
  expect(given).toEqual(["ship"])
  expect(byName("More answers")).toBeDefined()
  await act(async () => root.unmount())
})

it("arranges the answers by the card's width, and wraps a long label inside its button", () => {
  const sheet = readFileSync(
    resolve("src/desktop/workspace/ui/transcript/approval-card.css"),
    "utf8",
  )
  expect(sheet).toMatch(/container:\s*approval-answers\s*\/\s*inline-size/)
  expect(sheet).toContain("@container approval-answers (width < 380px)")
  expect(sheet).toContain("@container approval-top (width < 320px)")
  expect(sheet).not.toMatch(/@container approval-answers \(width < 280px\)/)
  expect(sheet).not.toMatch(/\.workspace-approval-always\s*\{\s*display:\s*none/)
  expect(sheet).toMatch(/\.workspace-approval-actions\s*\{[^}]*flex-wrap:\s*wrap/)
  expect(sheet).toMatch(/\.workspace-approval-allow\s*\{[^}]*flex-wrap:\s*wrap/)
  const answers = sheet.match(
    /\.workspace-approval-actions \.workspace-button\s*\{[^}]*\}/,
  )?.[0]
  expect(answers).toMatch(/max-width:\s*100%/)
  expect(answers).toMatch(/min-width:\s*0/)
  expect(answers).toMatch(/white-space:\s*normal/)
  expect(answers).toMatch(/overflow-wrap:\s*anywhere/)
  const word = sheet.match(/\.workspace-approval-word\s*\{[^}]*\}/)?.[0]
  expect(word).toMatch(/white-space:\s*pre/)
  expect(word).not.toMatch(/overflow-wrap/)
  expect(sheet).toMatch(/text-indent:\s*-2ch/)
})

it("takes the keyboard where a word is wider than the card, so the arrows scroll it", async () => {
  let report: () => void = () => {}
  class Observer {
    constructor(callback: () => void) {
      report = callback
    }
    observe() {}
    disconnect() {}
  }
  const was = globalThis.ResizeObserver
  Object.assign(globalThis, { ResizeObserver: Observer })
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ApprovalCommand command="xcrun notarytool submit Nessa_0.9.0_aarch64.dmg" />,
    ),
  )
  const block = host.querySelector<HTMLElement>(".workspace-approval-command")
  if (!block) throw new Error("no command")
  Object.defineProperty(block, "clientWidth", { configurable: true, value: 78 })
  Object.defineProperty(block, "scrollWidth", { configurable: true, value: 202 })
  await act(async () => report())
  expect(block.hasAttribute("data-overflow")).toBe(true)
  expect(block.tabIndex).toBe(0)
  const scrolled: number[] = []
  block.scrollBy = ((options: ScrollToOptions) =>
    scrolled.push(options.left ?? 0)) as never
  await act(async () => {
    block.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }),
    )
    block.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }))
  })
  expect(scrolled).toEqual([48, -48])
  Object.defineProperty(block, "scrollWidth", { configurable: true, value: 78 })
  await act(async () => report())
  expect(block.hasAttribute("tabindex")).toBe(false)
  await act(async () => root.unmount())
  Object.assign(globalThis, { ResizeObserver: was })
})

it("presses an answer once for a held key: its repeats press nothing", async () => {
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ApprovalActions options={offered} disabled={false} onAnswer={() => {}} />,
    ),
  )
  const allow = host.querySelector<HTMLButtonElement>(".workspace-approval-once")
  if (!allow) throw new Error("no Allow once")
  const key = (repeat: boolean) => {
    const event = new KeyboardEvent("keydown", {
      key: "Enter",
      code: "Enter",
      repeat,
      bubbles: true,
      cancelable: true,
    })
    allow.dispatchEvent(event)
    return event.defaultPrevented
  }
  expect(key(false)).toBe(false)
  expect(key(true)).toBe(true)
  await act(async () => root.unmount())
})

it("draws an agent's command in order, with a bidi control visible (#553)", async () => {
  const argument = "\u202Emoc.live@bob\u202C"
  const command = `send ${JSON.stringify({ to: argument })}`
  const root = createRoot(host)
  await act(async () => root.render(<ApprovalCommand command={command} />))
  const block = host.querySelector(".workspace-approval-command")
  const shown = block?.textContent?.replace(/^\$ /, "") ?? ""
  expect(shown).not.toMatch(bidiControls)
  expect(shown.indexOf("moc.live@bob")).toBeGreaterThan(shown.indexOf("\\u202e"))
  expect(block?.querySelector("bdi")?.getAttribute("dir")).toBe("ltr")
  expect(JSON.parse(shown.slice(shown.indexOf(" ")))).toEqual({ to: argument })
  await act(async () => root.unmount())
})

it("keeps an RTL tool left of its argument (#553)", async () => {
  const toolName = "\u05E9\u05DC\u05D5\u05DD"
  const command = `${toolName} ${JSON.stringify({ to: "bob@example.com" })}`
  const root = createRoot(host)
  await act(async () => root.render(<ApprovalCommand command={command} />))
  const block = host.querySelector(".workspace-approval-command")
  const shown = block?.textContent?.replace(/^\$ /, "") ?? ""
  const isolate = block?.querySelector("bdi")
  expect(isolate?.getAttribute("dir")).toBe("ltr")
  expect(shown.startsWith(`${toolName} `)).toBe(true)
  expect(JSON.parse(shown.slice(toolName.length + 1))).toEqual({ to: "bob@example.com" })
  await act(async () => root.unmount())
})
