// @vitest-environment jsdom
import { act, type ComponentProps } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type { ScorecardSource } from "../application/ports"
import type { Standing } from "../model/scorecard"
import { standingWords } from "../model/words"
import {
  finished,
  longCalls,
  needsOk,
  sampleNow,
  sampleScorecard,
  sampleSteers,
  veryLong,
} from "../testing"
import { ScorecardFocus } from "./scorecard-focus"
import { ScorecardRow } from "./scorecard-row"

let root: Root
let place: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

type Props = ComponentProps<typeof ScorecardFocus>

async function show(source: ScorecardSource, changed: Partial<Props> = {}) {
  const does = {
    onClose: vi.fn(),
    onBackToChat: vi.fn(),
    onShowInChat: vi.fn(),
    onOpenChanges: vi.fn(),
    onOpenRules: vi.fn(),
    onOpenChat: vi.fn(),
  }
  await act(async () =>
    root.render(
      <ClockProvider now={() => sampleNow} elapsed={() => 0}>
        <ScorecardFocus
          source={source}
          sessionId="chat"
          chatTitle="Split panes"
          projectName="desktop-app"
          at="1"
          container={null}
          agents={[{ id: "claude", name: "Claude" }]}
          {...does}
          {...changed}
        />
      </ClockProvider>,
    ),
  )
  return does
}

const all = <E extends HTMLElement = HTMLElement>(selector: string) => [
  ...document.body.querySelectorAll<E>(selector),
]
const button = (words: string) =>
  all<HTMLButtonElement>("button").find((each) => each.textContent?.includes(words))
const press = (at: HTMLElement | undefined) => {
  if (!at) throw new Error("nothing to press")
  return act(async () => at.click())
}
const picked = () => all<HTMLInputElement>("li .scorecard-check input")
const tab = () =>
  document.querySelector('.scorecard-tabs [aria-pressed="true"]')?.textContent
const groups = (section: string) =>
  all(`[data-section="${section}"] [data-group]`).map((each) => each.dataset.group)
const shownGroups = () => all("[data-group]").map((each) => each.dataset.group)
const write = (field: HTMLInputElement | HTMLTextAreaElement, words: string) =>
  act(async () => {
    const of = field instanceof HTMLInputElement ? HTMLInputElement : HTMLTextAreaElement
    Object.getOwnPropertyDescriptor(of.prototype, "value")?.set?.call(field, words)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
const choose = async (label: string, choice: string) => {
  const trigger = document.querySelector<HTMLElement>(`[aria-label^="${label}: "]`)
  await act(async () =>
    trigger?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )
  await press(all('[role="menuitemradio"]').find((each) => each.textContent === choice))
}
const escape = (at: Element | null | undefined) =>
  act(async () =>
    at?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
    ),
  )

it("[CHATSCORE-003|test|each-standing] says in one value how the chat stands", async () => {
  const standings: readonly Standing[] = [
    { state: "working" },
    { state: "stopped" },
    { state: "ready", isPushed: true, stillFailing: null },
    { state: "needs_ok", tool: "pnpm test" },
    { state: "needs_answer", question: "Where?" },
    { state: "stuck", failedTimes: 3 },
  ]
  const onOpen = vi.fn()
  for (const standing of standings) {
    await act(async () =>
      root.render(<ScorecardRow standing={standing} onOpen={onOpen} />),
    )
    expect(place.textContent).toBe(`Scorecard${standingWords(standing).short}`)
    await press(place.querySelector("button") ?? undefined)
  }
  expect(onOpen).toHaveBeenCalledTimes(standings.length)
})

it("[CHATSCORE-004|test|finished] shows the whole overview", async () => {
  await show(sampleScorecard())
  const lines = all("[aria-label='Overview'] li").map((each) => each.textContent)
  expect(lines).toHaveLength(7)
  expect(document.body.textContent).toContain("Ready for you to review")
  expect(lines).toContain("Testspnpm test pane-layout passed")
  expect(lines).toContain("Rules1 corrected")
  expect(lines).toContain("Cost$0.84")
  expect(lines).toContain("Time4m 26s, 1m 28s on you")
})

it("[CHATSCORE-004|test|unknown-left-out] leaves out what isn’t known", async () => {
  await show(
    sampleScorecard({
      overview: {
        ...finished,
        tests: null,
        changes: null,
        rules: null,
        steers: null,
        toolCalls: 0,
        costMicros: null,
        time: null,
      },
    }),
  )
  expect(all("[aria-label='Overview'] li").map((each) => each.textContent)).toEqual([
    "Tool calls0",
  ])
})

it("[CHATSCORE-004|test|rows-open] opens each row’s own place", async () => {
  const { onOpenChanges } = await show(sampleScorecard())
  await press(button("Changes"))
  expect(onOpenChanges).toHaveBeenCalledOnce()
  await press(button("Tests"))
  expect(tab()).toContain("Tool calls")
  expect(all("[data-group]").map((each) => each.dataset.group)).toEqual([
    "command:pnpm test pane-layout",
  ])
  expect(document.querySelector<HTMLInputElement>('[type="search"]')?.value).toBe(
    "pnpm test pane-layout",
  )
})

it("[CHATSCORE-004|test|waits-for-the-person] leads to the chat when it waits", async () => {
  const { onBackToChat } = await show(sampleScorecard({ overview: needsOk }))
  expect(document.body.textContent).toContain("To run pnpm test.")
  await press(button("Answer in chat"))
  expect(onBackToChat).toHaveBeenCalledOnce()
})

it("reads the overview again when the chat changes, and keeps it when that fails", async () => {
  const well = sampleScorecard()
  const overview = vi.fn(well.overview)
  await show({ ...well, overview })
  await show({ ...well, overview })
  expect(overview).toHaveBeenCalledTimes(2)
  const source = { ...well, overview }
  await show(source, { at: "2" })
  overview.mockResolvedValueOnce({ ok: false, why: "unanswered" })
  await show(source, { at: "3" })
  expect(document.body.textContent).toContain("Ready for you to review")
  expect(document.body.textContent).toContain("This may be out of date.")
})

const long = () => sampleScorecard({ overview: veryLong, calls: longCalls })

it("[CHATSCORE-005|test|very-long-chat] draws a few groups of a long chat, then more", async () => {
  await show(long(), { openOn: "tools" })
  expect(longCalls.length).toBeGreaterThan(1000)
  expect(all("[data-group]").length).toBeLessThanOrEqual(16)
  expect(groups("failing")).toEqual(["command:pnpm lint"])
  expect(groups("command")).not.toContain("command:pnpm lint")
  expect(groups("look")).toHaveLength(5)
  await press(all('[data-section="look"] .scorecard-more')[0])
  expect(groups("look")).toHaveLength(25)
  expect(new Set(groups("look")).size).toBe(25)
  expect(document.activeElement).toBe(
    all('[data-section="look"] [data-group] > button')[5],
  )
})

it("[CHATSCORE-005|test|search-and-filter] finds and filters", async () => {
  vi.useFakeTimers()
  await show(long(), { openOn: "tools" })
  const field = document.querySelector<HTMLInputElement>('[type="search"]')
  if (!field) throw new Error("no search")
  await write(field, "sidebar")
  await act(async () => vi.advanceTimersByTimeAsync(200))
  const found = all("[data-group]").map((each) => each.dataset.group)
  expect(found.length).toBeGreaterThan(0)
  expect(found.every((key) => key?.includes("sidebar"))).toBe(true)
  await write(field, "nothing like it")
  await act(async () => vi.advanceTimersByTimeAsync(200))
  expect(document.body.textContent).toContain("Nothing matches.")
  await write(field, "")
  await act(async () => vi.advanceTimersByTimeAsync(200))
  await choose("Show", "Failed")
  expect(all("[data-section]").map((each) => each.dataset.section)).toEqual(["failed"])
  expect(groups("failed")[0]).toBe("command:pnpm lint")
})

it("[CHATSCORE-005|test|open-a-group] opens a group to its runs, newest first", async () => {
  await show(long(), { openOn: "tools" })
  await press(all('[data-section="failing"] [data-group] > button')[0])
  const turns = () =>
    all(".scorecard-use > :first-child").map((each) =>
      Number(each.textContent?.replace("Turn ", "")),
    )
  expect(turns()).toHaveLength(5)
  await press(all(".scorecard-inner .scorecard-more")[0])
  expect(turns()).toHaveLength(25)
  expect(turns()).toEqual([...turns()].sort((a, b) => b - a))
})

it("[CHATSCORE-005|test|show-in-chat] leads from a run to its place in the chat", async () => {
  const { onShowInChat } = await show(sampleScorecard(), { openOn: "tools" })
  await press(button("git push"))
  expect(onShowInChat).toHaveBeenLastCalledWith({
    turnId: "turn-3",
    toolCallId: "call-3-6",
  })
  await press(button("pnpm test pane-layout"))
  await press(button("Passed later"))
  expect(onShowInChat).toHaveBeenLastCalledWith({
    turnId: "turn-3",
    toolCallId: "call-3-3",
  })
})

it("drops the answer to an older search", async () => {
  vi.useFakeTimers()
  const well = long()
  const waits = new Map<string, () => void>()
  await show(
    {
      ...well,
      tools: async (chat, ask, limit) => {
        if (ask.find) await new Promise<void>((go) => waits.set(ask.find, go))
        return well.tools(chat, ask, limit)
      },
    },
    { openOn: "tools" },
  )
  const field = document.querySelector<HTMLInputElement>('[type="search"]')
  if (!field) throw new Error("no search")
  for (const words of ["sidebar", "composer"]) {
    await write(field, words)
    await act(async () => vi.advanceTimersByTimeAsync(200))
  }
  await act(async () => waits.get("composer")?.())
  const found = shownGroups()
  expect(found.length).toBeGreaterThan(0)
  expect(found.every((group) => group?.includes("composer"))).toBe(true)
  await act(async () => waits.get("sidebar")?.())
  expect(shownGroups()).toEqual(found)
})

it("[CHATSCORE-006|test|each-rule-state] names each rule’s state and opens where it came up", async () => {
  const { onShowInChat, onOpenRules } = await show(sampleScorecard(), { openOn: "rules" })
  expect(
    all("[data-rule] [role='img']").map((each) => each.getAttribute("aria-label")),
  ).toEqual([
    "Broken, then corrected by you",
    "Followed, as the agent reports it",
    "Followed, as the agent reports it",
    "Did not come up",
  ])
  expect(document.querySelector('[data-rule="not_used"] button')).toBeNull()
  await press(button("Pane sizes"))
  await press(button("Four panes still split by share"))
  expect(onShowInChat).toHaveBeenCalledExactlyOnceWith({ turnId: "turn-2" })
  await press(button("All rules for desktop-app"))
  expect(onOpenRules).toHaveBeenCalledOnce()
})

it("[CHATSCORE-007|test|filter-pick-send] sends what was picked in one go", async () => {
  const source = sampleScorecard()
  const send = vi.spyOn(source, "send")
  const { onOpenChat } = await show(source, { openOn: "steers" })
  expect(picked()).toHaveLength(2)
  await choose("Steers from", "desktop-app")
  expect(picked()).toHaveLength(5)
  await press(button("Not sent yet"))
  expect(picked()).toHaveLength(4)
  await press(all('[aria-label="Select all"]')[0])
  expect(document.body.textContent).toContain("4 selected")
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  expect(send).toHaveBeenCalledExactlyOnceWith("chat", {
    requestId: expect.any(String),
    steerIds: ["not-yet", "token", "slide", "undid"],
    prompt: expect.stringContaining("Read these steers"),
    agentId: "claude",
    place: "project",
  })
  expect(onOpenChat).toHaveBeenCalledExactlyOnceWith("steers-chat-1")
})

it("[CHATSCORE-007|test|filtered-out-not-sent] forgets a pick that a filter takes away", async () => {
  await show(sampleScorecard(), { openOn: "steers" })
  await choose("Steers from", "All projects")
  await press(all('[aria-label="Select all"]')[0])
  expect(document.body.textContent).toContain(`${sampleSteers.length} selected`)
  await choose("Kind", "Undid an edit")
  expect(document.body.textContent).toContain("1 selected")
  await choose("Kind", "Any kind")
  expect(document.body.textContent).toContain("1 selected")
})

it("[CHATSCORE-007|test|send-refused] keeps the text and the picks when sending is refused", async () => {
  const { onOpenChat } = await show(
    { ...sampleScorecard(), send: async () => ({ ok: false, why: "unanswered" }) },
    { openOn: "steers" },
  )
  await press(picked()[0])
  await press(button("Send to an agent"))
  const field = document.querySelector("textarea")
  if (!field) throw new Error("no text")
  await write(field, "What do I repeat?")
  await press(button("Start chat"))
  expect(document.body.textContent).toContain("Nessa didn’t get an answer.")
  expect(document.querySelector("textarea")?.value).toBe("What do I repeat?")
  expect(picked().map((each) => each.checked)).toEqual([true, false])
  expect(onOpenChat).not.toHaveBeenCalled()
})

it("[CHATSCORE-008|test|each-state] says that it can’t be read, and tries again", async () => {
  const well = sampleScorecard()
  let isDown = true
  await show(
    {
      ...well,
      tools: async (chat, ask, limit) =>
        isDown ? { ok: false, why: "unanswered" } : well.tools(chat, ask, limit),
    },
    { openOn: "tools" },
  )
  expect(document.body.textContent).toContain("Can’t show the scorecard")
  isDown = false
  await press(button("Try again"))
  expect(all("[data-group]").length).toBeGreaterThan(0)
})

it("[CHATSCORE-008|test|each-state] says when it looks and when there is nothing", async () => {
  const never = () => new Promise<never>(() => {})
  await show({
    ...sampleScorecard({ calls: [], rules: [], steers: [] }),
    overview: never,
  })
  expect(document.body.textContent).toContain("Looking")
  for (const [openOn, words] of [
    ["tools", "No tool calls yet."],
    ["rules", "This chat was told no rules."],
    ["steers", "No steers here."],
  ] as const) {
    await act(async () => root.render(null))
    await show(sampleScorecard({ calls: [], rules: [], steers: [] }), { openOn })
    expect(document.body.textContent).toContain(words)
  }
})

it("[CHATSCORE-008|test|escape-in-steps] leaves the search and the sending form before the view", async () => {
  const { onClose } = await show(sampleScorecard(), { openOn: "steers" })
  await press(picked()[0])
  await press(button("Send to an agent"))
  await escape(document.querySelector("textarea"))
  expect(document.querySelector("textarea")).toBeNull()
  expect(document.body.textContent).toContain("1 selected")
  expect(onClose).not.toHaveBeenCalled()
  await press(all(".scorecard-tabs button")[0])
  await escape(document.querySelector('[role="dialog"]'))
  expect(onClose).toHaveBeenCalledOnce()
})

it("[CHATSCORE-008|test|escape-in-steps] clears a search before it closes the view", async () => {
  vi.useFakeTimers()
  const { onClose } = await show(sampleScorecard(), { openOn: "tools" })
  const field = document.querySelector<HTMLInputElement>('[type="search"]')
  if (!field) throw new Error("no search")
  await write(field, "pane")
  await escape(field)
  expect(field.value).toBe("")
  expect(onClose).not.toHaveBeenCalled()
  await escape(field)
  expect(onClose).toHaveBeenCalledOnce()
})

it("[CHATSCORE-008|test|escape-in-steps] keeps the text when Escape comes from the list", async () => {
  const { onClose } = await show(sampleScorecard(), { openOn: "steers" })
  await press(picked()[0])
  await press(button("Send to an agent"))
  picked()[1]?.focus()
  await escape(picked()[1])
  expect(onClose).not.toHaveBeenCalled()
  expect(document.querySelector("textarea")).toBeNull()
})

it("[CHATSCORE-009|test|lost-answer] tries a lost send again as the same request", async () => {
  const send = vi.fn<ScorecardSource["send"]>(async () => ({
    ok: false,
    why: "unanswered",
  }))
  await show({ ...sampleScorecard(), send }, { openOn: "steers" })
  await press(picked()[0])
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  await press(button("Cancel"))
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  const ids = send.mock.calls.map(([, { requestId }]) => requestId)
  expect(ids).toHaveLength(2)
  expect(new Set(ids).size).toBe(1)
})

it("[CHATSCORE-009|test|held-while-sending] can’t be changed while it sends, but the view can be closed", async () => {
  let answer: () => void = () => {}
  const well = sampleScorecard()
  const { onOpenChat, onClose } = await show(
    {
      ...well,
      send: async (...sent) => {
        await new Promise<void>((go) => (answer = go))
        return well.send(...sent)
      },
    },
    { openOn: "steers" },
  )
  await press(picked()[0])
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  expect(button("Cancel")?.disabled).toBe(true)
  expect(picked().every((each) => each.disabled)).toBe(true)
  await escape(document.querySelector("textarea"))
  expect(button("Starting")).toBeDefined()
  expect(onClose).toHaveBeenCalledOnce()
  await act(async () => answer())
  expect(onOpenChat).toHaveBeenCalledOnce()
})

const sendFirst = async () => {
  await press(picked()[0])
  await press(button("Send to an agent"))
  await press(button("Start chat"))
}
const requests = (send: { mock: { calls: Parameters<ScorecardSource["send"]>[] } }) =>
  new Set(send.mock.calls.map(([, { requestId }]) => requestId)).size

it.each([
  ["got no answer", async () => ({ ok: false, why: "unanswered" }) as const],
  ["was still out", () => new Promise<never>(() => {})],
])(
  "[CHATSCORE-009|test|lost-answer] sends the same request when the view was closed and the first %s",
  async (_, answer) => {
    const send = vi.fn<ScorecardSource["send"]>(answer)
    const source = { ...sampleScorecard(), send }
    for (const _ of [1, 2]) {
      await show(source, { openOn: "steers" })
      await sendFirst()
      await act(async () => root.render(null))
    }
    expect(send).toHaveBeenCalledTimes(2)
    expect(requests(send)).toBe(1)
  },
)

it("[CHATSCORE-009|test|lost-answer] sends a new request after the first opened its chat", async () => {
  const send = vi.fn<ScorecardSource["send"]>(async () => {
    await new Promise((go) => setTimeout(go))
    return { ok: true, value: { sessionId: "started" } }
  })
  const source = { ...sampleScorecard(), send }
  for (const _ of [1, 2]) {
    const onOpenChat = vi.fn(() => root.render(null))
    await show(source, { openOn: "steers", onOpenChat })
    await sendFirst()
    await act(async () => new Promise((go) => setTimeout(go, 5)))
    expect(onOpenChat).toHaveBeenCalledOnce()
    expect(document.querySelector('[role="dialog"]')).toBeNull()
  }
  expect(requests(send)).toBe(2)
})

it("gets more of the list it shows, not of a search still out", async () => {
  vi.useFakeTimers()
  const well = long()
  const moreTools = vi.fn(well.moreTools)
  await show(
    {
      ...well,
      moreTools,
      tools: (chat, ask, limit) =>
        ask.find ? new Promise(() => {}) : well.tools(chat, ask, limit),
    },
    { openOn: "tools" },
  )
  const field = document.querySelector<HTMLInputElement>('[type="search"]')
  if (!field) throw new Error("no search")
  await write(field, "tsx")
  await act(async () => vi.advanceTimersByTimeAsync(200))
  await press(all('[data-section="look"] .scorecard-more')[0])
  expect(moreTools.mock.calls[0]?.[1]).toEqual({ find: "", show: "everything" })
})

it("reads the list again when its next part has moved", async () => {
  const well = long()
  const tools = vi.fn(well.tools)
  await show(
    { ...well, tools, moreTools: async () => ({ ok: false, why: "moved" }) },
    { openOn: "tools" },
  )
  expect(tools).toHaveBeenCalledOnce()
  await press(all('[data-section="look"] .scorecard-more')[0])
  expect(tools).toHaveBeenCalledTimes(2)
  expect(button("Couldn’t get more")).toBeUndefined()
})

it("leaves the focus in the search when more rows come late", async () => {
  const well = long()
  let answer: () => void = () => {}
  await show(
    {
      ...well,
      moreTools: async (...ask) => {
        await new Promise<void>((go) => (answer = go))
        return well.moreTools(...ask)
      },
    },
    { openOn: "tools" },
  )
  await press(all('[data-section="look"] .scorecard-more')[0])
  const field = document.querySelector<HTMLInputElement>('[type="search"]')
  field?.focus()
  await act(async () => answer())
  expect(groups("look")).toHaveLength(25)
  expect(document.activeElement).toBe(field)
})

it("never leaves one chat’s rows under another", async () => {
  const well = sampleScorecard()
  const source: ScorecardSource = {
    ...well,
    tools: async (chat, ...ask) =>
      chat === "chat" ? well.tools(chat, ...ask) : { ok: false, why: "denied" },
  }
  await show(source, { openOn: "tools" })
  expect(all("[data-group]").length).toBeGreaterThan(0)
  await show(source, { openOn: "tools", sessionId: "other" })
  expect(all("[data-group]")).toHaveLength(0)
  expect(document.body.textContent).toContain("Can’t show the scorecard")
})

it("sends to an agent that was listed after the view opened", async () => {
  const source = sampleScorecard()
  const send = vi.spyOn(source, "send")
  await show(source, { openOn: "steers", agents: [] })
  await press(picked()[0])
  expect(button("Send to an agent")?.disabled).toBe(true)
  await show(source, { openOn: "steers" })
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  expect(send.mock.calls[0]?.[1].agentId).toBe("claude")
})

it("shows this chat’s steers however old they are", async () => {
  const [first] = sampleSteers
  if (!first) throw new Error("no steers")
  await show(sampleScorecard({ steers: [{ ...first, isThisChat: true, atMs: 0 }] }), {
    openOn: "steers",
  })
  expect(picked()).toHaveLength(1)
})

it("[CHATSCORE-009|test|lost-answer] keeps the text, picks and request in another tab", async () => {
  const send = vi.fn<ScorecardSource["send"]>(async () => ({
    ok: false,
    why: "unanswered",
  }))
  await show({ ...sampleScorecard(), send }, { openOn: "steers" })
  await press(picked()[0])
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  await press(all(".scorecard-tabs button")[0])
  await press(all(".scorecard-tabs button")[3])
  expect(picked().map((each) => each.checked)).toEqual([true, false])
  await press(button("Start chat"))
  expect(new Set(send.mock.calls.map(([, { requestId }]) => requestId)).size).toBe(1)
  expect(send).toHaveBeenCalledTimes(2)
})

it("[CHATSCORE-009|test|held-while-sending] opens the chat when the answer comes in another tab", async () => {
  let answer: () => void = () => {}
  const well = sampleScorecard()
  const { onOpenChat } = await show(
    {
      ...well,
      send: async (...sent) => {
        await new Promise<void>((go) => (answer = go))
        return well.send(...sent)
      },
    },
    { openOn: "steers" },
  )
  await press(picked()[0])
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  await press(all(".scorecard-tabs button")[0])
  await act(async () => answer())
  expect(onOpenChat).toHaveBeenCalledOnce()
})

it("closes the form with the last pick, and keeps its text", async () => {
  await show(sampleScorecard(), { openOn: "steers" })
  await press(picked()[0])
  await press(button("Send to an agent"))
  const field = document.querySelector("textarea")
  if (!field) throw new Error("no text")
  await write(field, "What do I repeat?")
  await press(picked()[0])
  await press(picked()[0])
  expect(document.querySelector("textarea")).toBeNull()
  await press(button("Send to an agent"))
  expect(document.querySelector("textarea")?.value).toBe("What do I repeat?")
})

it("drops a late “moved” of a list that was searched since", async () => {
  vi.useFakeTimers()
  const well = long()
  const tools = vi.fn(well.tools)
  let answer: () => void = () => {}
  await show(
    {
      ...well,
      tools,
      moreTools: async () => {
        await new Promise<void>((go) => (answer = go))
        return { ok: false, why: "moved" }
      },
    },
    { openOn: "tools" },
  )
  await press(all('[data-section="look"] .scorecard-more')[0])
  const field = document.querySelector<HTMLInputElement>('[type="search"]')
  if (!field) throw new Error("no search")
  await write(field, "sidebar")
  await act(async () => vi.advanceTimersByTimeAsync(200))
  const found = shownGroups()
  expect(found.length).toBeGreaterThan(0)
  expect(found.every((group) => group?.includes("sidebar"))).toBe(true)
  await act(async () => answer())
  expect(tools).toHaveBeenCalledTimes(2)
  expect(shownGroups()).toEqual(found)
})

it("[CHATSCORE-009|test|lost-answer] keeps picks from a later part in another tab", async () => {
  const [first] = sampleSteers
  if (!first) throw new Error("no steers")
  const send = vi.fn<ScorecardSource["send"]>(async () => ({
    ok: false,
    why: "unanswered",
  }))
  const steers = Array.from({ length: 30 }, (_, at) => ({
    ...first,
    id: `steer-${at}`,
    isThisChat: true,
  }))
  await show({ ...sampleScorecard({ steers }), send }, { openOn: "steers" })
  await press(all(".scorecard-more")[0])
  await press(all('[aria-label="Select all"]')[0])
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  await press(all(".scorecard-tabs button")[0])
  await press(all(".scorecard-tabs button")[3])
  await press(button("Start chat"))
  expect(send.mock.calls.map(([, { steerIds }]) => steerIds.length)).toEqual([30, 30])
  expect(new Set(send.mock.calls.map(([, { requestId }]) => requestId)).size).toBe(1)
})

it("[CHATSCORE-008|test|escape-in-steps] closes at once when a refused filter took the form away", async () => {
  const well = sampleScorecard()
  const { onClose } = await show(
    {
      ...well,
      steers: async (chat, ask, limit) =>
        ask.place === "chat"
          ? well.steers(chat, ask, limit)
          : { ok: false, why: "unanswered" },
    },
    { openOn: "steers" },
  )
  await press(picked()[0])
  await press(button("Send to an agent"))
  await choose("Steers from", "All projects")
  expect(document.querySelector("textarea")).toBeNull()
  await escape(document.querySelector('[role="dialog"]'))
  expect(onClose).toHaveBeenCalledOnce()
})

const manySteers = (count: number) => {
  const [first] = sampleSteers
  if (!first) throw new Error("no steers")
  return Array.from({ length: count }, (_, at) => ({
    ...first,
    id: `steer-${at}`,
    isThisChat: true,
  }))
}

it("[CHATSCORE-009|test|lost-answer] sends the same request from another list of steers", async () => {
  const send = vi.fn<ScorecardSource["send"]>(async () => ({
    ok: false,
    why: "unanswered",
  }))
  await show(
    { ...sampleScorecard({ steers: manySteers(3) }), send },
    { openOn: "steers" },
  )
  await press(picked()[0])
  await press(picked()[1])
  await press(button("Send to an agent"))
  await press(button("Start chat"))
  await choose("Steers from", "All projects")
  await press(button("Start chat"))
  expect(send.mock.calls.map(([, { place }]) => place)).toEqual(["chat", "everywhere"])
  expect(new Set(send.mock.calls.map(([, { requestId }]) => requestId)).size).toBe(1)
})

const movedAfter = async (again: number) => {
  const well = sampleScorecard({ steers: manySteers(50) })
  const fewer = sampleScorecard({ steers: manySteers(again) })
  let reads = 0
  let parts = 0
  await show(
    {
      ...well,
      steers: (chat, ask, limit) =>
        (reads++ === 0 ? well : fewer).steers(chat, ask, limit),
      moreSteers: async (chat, ask, after) =>
        parts++ === 0 ? well.moreSteers(chat, ask, after) : { ok: false, why: "moved" },
    },
    { openOn: "steers" },
  )
  await press(all(".scorecard-more")[0])
  await press(picked()[30])
  await press(button("Send to an agent"))
  await press(all(".scorecard-more")[0])
  expect(reads).toBe(2)
  expect(picked()).toHaveLength(20)
}

it("[CHATSCORE-007|test|list-read-again] keeps a pick from a later part when the list is read again", async () => {
  await movedAfter(49)
  expect(document.querySelector(".scorecard-foot")?.textContent).toContain("1 steer,")
  await press(picked()[0])
  expect(document.querySelector(".scorecard-foot")?.textContent).toContain("2 steers,")
})

it("[CHATSCORE-007|test|list-read-again] forgets a pick that the whole list no longer has", async () => {
  await movedAfter(20)
  expect(document.querySelector(".scorecard-foot")).toBeNull()
})

it("[CHATSCORE-007|test|filter-pick-send] counts a picked steer once when a later part repeats it", async () => {
  const steers = manySteers(30)
  const well = sampleScorecard({ steers })
  await show(
    {
      ...well,
      moreSteers: async () => ({
        ok: true,
        value: { items: steers.slice(19), more: null },
      }),
    },
    { openOn: "steers" },
  )
  await press(picked()[19])
  await press(all(".scorecard-more")[0])
  expect(document.querySelector(".scorecard-foot")?.textContent).toContain("1 selected")
})
