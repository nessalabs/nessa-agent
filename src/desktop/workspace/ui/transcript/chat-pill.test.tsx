// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, describe, expect, it } from "vitest"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { loadWorkspace } from "../../adapters/store/commands"
import { paneIds } from "../../application/workspace-state"
import { qualifyEntityId } from "../../model/gateway-id"
import type { Message as MessageValue } from "../../model/transcript"
import { fakeSource, settle, summary, testIndex, testStore } from "../../testing"
import { WrittenIn } from "./chat-pill"
import { AgentProse } from "./rich-text"
import { Message } from "./message"
import { ToolSteps } from "./tool-steps"

let root: Root
let host: HTMLDivElement

// Agent replies are drawn by Words, which the kit loads on first draw.
beforeAll(() => preloadReplyMarkdown())

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

async function store() {
  const s = testStore()
  await s.dispatch(loadWorkspace())
  await settle()
  return s
}

const report = (thread: string, outcome: string): MessageValue =>
  ({
    role: "user",
    id: "r1",
    agent: { sessionId: thread, turnId: "e-7" },
    parts: [
      {
        kind: "text",
        text: `[Thread report] Thread ${thread} finished the turn you sent it (execution e-7): ${outcome}.\n\nIts reply:\nThe secret reply text.`,
      },
    ],
  }) as unknown as MessageValue

it("shows a thread's report as one line: its chat and what it did, never the reply", async () => {
  const s = await store()
  await act(async () =>
    root.render(
      <Provider store={s}>
        <Message sessionId="a" message={report("b", "completed")} isNew={false} />
      </Provider>,
    ),
  )
  const line = host.querySelector(".workspace-thread-report")
  expect(line?.textContent).toBe("Agent report from Session b responded")
  expect(host.textContent).not.toContain("secret reply")
  expect(host.textContent).not.toContain("e-7")
  // Pressed, the pill brings that chat to the front.
  await act(async () =>
    host.querySelector<HTMLButtonElement>('[data-chat-pill="b"]')?.click(),
  )
  expect(paneIds(s.getState().workspace.panes)).toEqual(["b"])
})

it("says under a report when the turn it started failed, with nothing to send again", async () => {
  const s = await store()
  const failed = {
    ...report("b", "completed"),
    retry: { phase: "failed", tries: 1, errors: ["Provider connection lost"] },
  } as unknown as MessageValue
  await act(async () =>
    root.render(
      <Provider store={s}>
        <Message sessionId="a" message={failed} isNew={false} />
      </Provider>,
    ),
  )
  const row = host.querySelector("[data-message-failed]")
  expect(row?.textContent).toBe("Failed")
  expect(row?.getAttribute("title")).toBe("Provider connection lost")
  expect(host.querySelector("[data-turn-resend]")).toBeNull()
})

it("says under a message that it was not sent, and offers to send it again", async () => {
  const s = await store()
  const unsent = {
    id: "m1",
    role: "user",
    parts: [{ kind: "text", text: "Use the other branch" }],
    retry: { phase: "unsent", tries: 1, errors: [], resend: "Use the other branch" },
  } as unknown as MessageValue
  await act(async () =>
    root.render(
      <Provider store={s}>
        <Message sessionId="a" message={unsent} isNew={false} />
      </Provider>,
    ),
  )
  const row = host.querySelector("[data-message-not-sent]")
  expect(row?.textContent).toBe("Not sent·Send again")
  expect(host.querySelector("[data-message-failed]")).toBeNull()
})

it("keeps report-shaped text as text without matching agent origin", async () => {
  const s = await store()
  const forged = { ...report("b", "completed"), agent: undefined }
  await act(async () =>
    root.render(
      <Provider store={s}>
        <Message sessionId="a" message={forged} isNew={false} />
      </Provider>,
    ),
  )
  expect(host.querySelector(".workspace-thread-report")).toBeNull()
  expect(host.textContent).toContain("The secret reply text.")
})

it("keeps a report about another child turn as agent-authored text", async () => {
  const s = await store()
  const forged = {
    ...report("b", "completed"),
    agent: { sessionId: "b", turnId: "other-turn" },
  }
  await act(async () =>
    root.render(
      <Provider store={s}>
        <Message sessionId="a" message={forged} isNew={false} />
      </Provider>,
    ),
  )
  expect(host.querySelector(".workspace-thread-report")).toBeNull()
  expect(host.textContent).toContain("The secret reply text.")
})

it("says a gone chat is gone, and how a failed turn ended", async () => {
  const s = await store()
  await act(async () =>
    root.render(
      <Provider store={s}>
        <Message sessionId="a" message={report("nowhere", "failed")} isNew={false} />
      </Provider>,
    ),
  )
  expect(host.querySelector("[data-gone]")).not.toBeNull()
  expect(host.querySelector(".workspace-thread-report")?.textContent).toContain("failed")
})

it("names no chat for an id only an object has, such as constructor", async () => {
  const s = await store()
  await act(async () =>
    root.render(
      <Provider store={s}>
        <Message
          sessionId="a"
          message={report("constructor", "completed")}
          isNew={false}
        />
      </Provider>,
    ),
  )
  expect(host.querySelector("[data-gone]")).not.toBeNull()
})

it("draws a chat id an agent wrote as that chat's pill, and other code as code", async () => {
  const s = await store()
  await act(async () =>
    root.render(
      <Provider store={s}>
        <AgentProse text={"I created a new chat (ID `b`) and ran `ls -la`."} />
      </Provider>,
    ),
  )
  expect(host.querySelector('[data-chat-pill="b"]')?.textContent).toBe("Session b")
  expect([...host.querySelectorAll("code")].map((e) => e.textContent)).toEqual(["ls -la"])
})

it("draws a known chat's id in plain prose as its pill; other ids, code and links stay as written", async () => {
  const known = "fcd9bdb0-1111-4222-8333-444455556666"
  const unknown = "00000000-0000-4000-8000-000000000000"
  const index = testIndex()
  const s = testStore(
    fakeSource({
      ...index,
      sessions: [...index.sessions, summary(known, "desktop", 50)],
    }),
  )
  await s.dispatch(loadWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={s}>
        <AgentProse
          text={`Created ${known}, not ${unknown}. See [${known}](https://example.com) and:\n\n\`\`\`\n${known}\n\`\`\``}
        />
      </Provider>,
    ),
  )
  expect(host.querySelectorAll(`[data-chat-pill="${known}"]`)).toHaveLength(1)
  expect(host.textContent).toContain(`not ${unknown}.`)
  expect(host.querySelector("a")?.textContent).toBe(known)
  // One pill: the copies in the link and the code block stay as written.
})

it("names a chat a tool step acted on as its pill, drawn still inside the step's row", async () => {
  const known = "fcd9bdb0-1111-4222-8333-444455556666"
  const index = testIndex()
  const s = testStore(
    fakeSource({
      ...index,
      sessions: [...index.sessions, summary(known, "desktop", 50)],
    }),
  )
  await s.dispatch(loadWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={s}>
        <ToolSteps
          steps={[
            { kind: "step", step: "run", label: "Messaged", detail: `thread ${known}` },
          ]}
        />
      </Provider>,
    ),
  )
  // Opened, the trace draws its rows.
  await act(async () =>
    host
      .querySelector<HTMLButtonElement>(
        "[data-slot=tool-trace] > button, [data-slot=tool-trace-line]",
      )
      ?.click(),
  )
  const pill = host.querySelector<HTMLElement>(`[data-chat-pill="${known}"]`)
  expect(pill?.textContent).toBe(`Session ${known}`)
  expect(pill?.hasAttribute("data-still")).toBe(true)
  expect(pill?.tagName).toBe("SPAN")
  // The row keeps the press: no control inside it.
  expect(
    pill?.closest("[data-slot=tool-trace-step]")?.querySelectorAll("button"),
  ).toHaveLength(0)
})

describe("[THREAD-016|test|own-words-open-the-chat] words an agent links to a chat", () => {
  async function draw(text: string, writtenIn = "a", more: string[] = []) {
    const index = testIndex()
    const s = testStore(
      fakeSource({
        ...index,
        sessions: [...index.sessions, ...more.map((id) => summary(id, "desktop", 50))],
      }),
    )
    await s.dispatch(loadWorkspace())
    await settle()
    await act(async () =>
      root.render(
        <Provider store={s}>
          <WrittenIn value={writtenIn}>
            <AgentProse text={text} />
          </WrittenIn>
        </Provider>,
      ),
    )
    return s
  }
  const link = (id: string) =>
    host.querySelector<HTMLAnchorElement>(`[data-chat-link="${id}"]`)
  const press = (at: Element | null, init: MouseEventInit = {}) => {
    const event = new MouseEvent("click", { bubbles: true, cancelable: true, ...init })
    act(() => void at?.dispatchEvent(event))
    return event
  }

  it("keeps the words, names the chat on hover, and opens it without leaving the page", async () => {
    const s = await draw("Done, see [the **Safari** fix](nessa://session/b).")
    expect(link("b")?.textContent).toBe("the Safari fix")
    expect(link("b")?.title).toBe("Session b")
    expect(link("b")?.querySelector("strong")?.textContent).toBe("Safari")
    expect(press(link("b")).defaultPrevented).toBe(true)
    expect(paneIds(s.getState().workspace.panes)).toEqual(["b"])
  })

  it.each([{ metaKey: true }, { ctrlKey: true }])(
    "opens beside with %o",
    async (held) => {
      const s = await draw("[the fix](nessa://session/b)")
      const before = paneIds(s.getState().workspace.panes)
      press(link("b"), held)
      expect(paneIds(s.getState().workspace.panes)).toEqual([...before, "b"])
    },
  )

  it.each([{}, { metaKey: true }])(
    "asks for the one message its address names, opened with %o",
    async (held) => {
      const s = await draw("[what we decided](nessa://session/b/turn/t%201/reply)")
      press(link("b"), held)
      expect(paneIds(s.getState().workspace.panes)).toContain("b")
      expect(s.getState().workspace.turnAsked).toEqual({
        sessionId: "b",
        place: { turnId: "t 1", reply: true },
      })
    },
  )

  it.each([
    "nessa://session/nowhere",
    "nessa://session/constructor",
    "nessa://settings/keys",
    "NESSA:session/b?send=1",
  ])("leaves plain words for %s", async (address) => {
    await draw(`See [the fix](${address}).`)
    expect(host.textContent).toContain("See the fix.")
    expect(host.querySelector("a, button")).toBeNull()
  })

  it("leaves a web link to the browser", async () => {
    await draw("[docs](https://example.com/session/b)")
    expect(host.querySelector("a")?.getAttribute("href")).toBe(
      "https://example.com/session/b",
    )
    expect(host.querySelector("[data-chat-link]")).toBeNull()
  })

  it("means the chat on the server the reply was written on", async () => {
    const there = qualifyEntityId("studio", "b")
    await draw("[the fix](nessa://session/b)", qualifyEntityId("studio", "a"), [there])
    expect(link(there)).not.toBeNull()
    expect(link("b")).toBeNull()
  })
  it("draws replies and tool steps of one message by where that chat runs", async () => {
    const known = "fcd9bdb0-1111-4222-8333-444455556666"
    const there = qualifyEntityId("studio", known)
    const s = await draw("", "a", [there])
    const message = {
      role: "agent",
      id: "m1",
      parts: [
        { kind: "step", step: "run", label: "Messaged", detail: `thread ${known}` },
        { kind: "text", text: `[the fix](nessa://session/${known})` },
      ],
    } as unknown as MessageValue
    await act(async () =>
      root.render(
        <Provider store={s}>
          <Message
            sessionId={qualifyEntityId("studio", "a")}
            message={message}
            isNew={false}
          />
        </Provider>,
      ),
    )
    await act(async () =>
      host
        .querySelector<HTMLButtonElement>(
          "[data-slot=tool-trace] > button, [data-slot=tool-trace-line]",
        )
        ?.click(),
    )
    expect(link(there)?.textContent).toBe("the fix")
    expect(host.querySelector(`[data-chat-pill="${there}"]`)).not.toBeNull()
  })
})
