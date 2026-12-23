// @vitest-environment jsdom
/**
 * A pane's composer shows the model its next message is sent with, whoever
 * changed it: the workspace's `modelForNextTurn` is the one owner, and the
 * picker renders from it. An agent's `chooseModel` and a newer summary from
 * the source each change what the picker shows while the composer stays
 * mounted, and the next message goes with what was shown.
 */
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import {
  chooseModel,
  followWorkspace,
  loadWorkspace,
  newSession,
  openSession,
  sendMessage,
  setComposerText,
} from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { WorkspaceSourceError, WorkspaceModelError } from "../../application/ports"
import { emptyTranscript, type Transcript } from "../../model/transcript"
import described from "../../../../../protocol/defaults/agents-described.json"
import { learnAgents } from "../../../../onboarding/model/onboarding"
import { ReplyPill } from "../overview/reply-pill"
import { ClockProvider } from "../../../../clock"
import type { ModelRef } from "../../model/workspace-index"
import {
  astra,
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
  type FakeSource,
} from "../../testing"
import { Conversation, PaneHome } from "./conversation"
import { WorkspaceSendFailure } from "../send-failure"

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  // Advanced, so the composer shows its model chip (`app-mode`); Simple's + is `composer.test.tsx`'s.
  localStorage.setItem(
    "nessa.desktop.app-mode",
    JSON.stringify({ mode: "advanced", picks: {} }),
  )
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

type Store = ReturnType<typeof testStore>

async function mount(store: Store, content: React.ReactNode) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          {content}
        </ClockProvider>
      </Provider>,
    ),
  )
}

async function conversation(source: FakeSource = fakeSource()) {
  const store = testStore(source)
  store.dispatch(followWorkspace())
  await store.dispatch(loadWorkspace())
  await settle()
  await mount(store, <Conversation sessionId="a" onHeadingVisible={() => {}} />)
  return { store, source }
}

/** The model the composer's picker shows. */
const shownModel = () =>
  host.querySelector(".desktop-chip-model")?.getAttribute("aria-label") ?? ""
const field = () => host.querySelector('textarea[aria-label="Message"]')
/** What the picker says, as its tooltip, and whether it marks a warning. */
const pickerAnchor = () =>
  host.querySelector(".desktop-chip-model")?.closest(".desktop-tip-anchor")
const pickerSays = () => pickerAnchor()?.getAttribute("data-tooltip")
const pickerWarns = () => pickerAnchor()?.getAttribute("data-attention") === "warning"
/** The composer holds the draft and its row of controls, and nothing that says anything. */
const composerSaysNothing = () => {
  const form = host.querySelector(".desktop-composer")
  return (
    !!form &&
    [...form.children].every((child) =>
      ["desktop-composer-body", "desktop-composer-row", "desktop-composer-wake"].some(
        (name) => child.classList.contains(name),
      ),
    ) &&
    !form.querySelector('[role="status"], [role="alert"], [aria-live]')
  )
}

/** The model the source was asked to send the last message with. */
async function sentWith(store: Store, source: FakeSource, sessionId: string) {
  await act(async () => {
    await store.dispatch(sendMessage({ sessionId, text: "next", initiator: "person" }))
  })
  const sends = source.calls.filter((call) => call[0] === "send")
  return (sends.at(-1)?.[1] as { model?: ModelRef } | undefined)?.model
}

describe("Send before the window knows which agent runs the chat", () => {
  const known = described as Parameters<typeof learnAgents>[0]
  const forget = () => learnAgents({ ...known, agents: [] })
  afterEach(() => learnAgents(known))
  const sendButton = () =>
    host.querySelector<HTMLButtonElement>('button[aria-label="Send"]')
  const sends = (source: FakeSource) => source.calls.filter((call) => call[0] === "send")

  it.each([
    ["the pane", <Conversation sessionId="a" onHeadingVisible={() => {}} />],
    ["the overview", <ReplyPill sessionId="a" agent="Claude" onLeave={() => {}} />],
  ])(
    "[TURN-017|test|send-waits-for-the-agent] waits in %s, keeps the words, and sends them after",
    async (_place, view) => {
      const { store, source } = await conversation()
      await mount(store, view)
      await act(async () => {
        forget()
        store.dispatch(setComposerText({ sessionId: "a", text: "Keep me." }))
      })
      const outcome = await store.dispatch(
        sendMessage({
          sessionId: "a",
          initiator: "person",
          selection: { draft: store.getState().workspace.composerText["a"] },
        }),
      )
      expect(outcome).toBe("not-asked")
      expect(sendButton()?.disabled).toBe(true)
      expect(store.getState().workspace.composerText["a"]?.text).toBe("Keep me.")
      expect(sends(source)).toHaveLength(0)

      await act(async () => learnAgents(known))
      expect(sendButton()?.disabled).toBe(false)
      await act(async () => sendButton()?.click())
      expect(sends(source)).toHaveLength(1)
      expect(store.getState().workspace.composerText["a"]).toBeUndefined()
    },
  )
})

describe("a pane's composer shows the model the next message is sent with", () => {
  it("shows a staged pick at once and sends on it once the source takes it", async () => {
    const { store, source } = await conversation()
    expect(shownModel()).toContain("Claude Opus 5")
    const mounted = field()
    await act(async () => {
      store.dispatch(chooseModel({ sessionId: "a", model: astra }))
    })
    expect(field()).toBe(mounted)
    expect(shownModel()).toContain("GPT-6 Astra")
    expect(host.querySelector(".desktop-chip-model")?.getAttribute("disabled")).toBeNull()
    expect(source.calls.some((call) => call[0] === "setModel")).toBe(false)
    expect(await sentWith(store, source, "a")).toEqual(astra)
    const order = source.calls.map((call) => call[0])
    expect(order.indexOf("setModel")).toBeLessThan(order.indexOf("send"))
  })

  it("takes a staged pick back when the session's own model is picked again", async () => {
    const { store, source } = await conversation()
    await act(async () => {
      store.dispatch(chooseModel({ sessionId: "a", model: astra }))
    })
    await act(async () => {
      store.dispatch(
        chooseModel({
          sessionId: "a",
          model: store.getState().workspace.sessions.a.model,
        }),
      )
    })
    expect(shownModel()).toContain("Claude Opus 5")
    expect(await sentWith(store, source, "a")).toEqual(
      store.getState().workspace.sessions.a.model,
    )
    expect(source.calls.some((call) => call[0] === "setModel")).toBe(false)
  })

  it("follows a newer summary that moves the session to another model", async () => {
    const { store, source } = await conversation()
    const mounted = field()
    await act(async () => {
      source.emit({
        kind: "session",
        session: summary("a", "desktop", 500, "idle", { model: astra, revision: 2 }),
      })
      await settle()
    })
    expect(field()).toBe(mounted)
    expect(shownModel()).toContain("GPT-6 Astra")
    expect(await sentWith(store, source, "a")).toEqual(astra)
  })

  it("follows a model chosen for a new session's home", async () => {
    const source = fakeSource()
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    await settle()
    const draftId = store.dispatch(newSession())
    if (!draftId) throw new Error("no draft")
    await mount(store, <PaneHome sessionId={draftId} onSend={() => {}} />)
    expect(shownModel()).toContain("Claude Opus 5")
    await act(async () => {
      store.dispatch(chooseModel({ sessionId: draftId, model: astra }))
    })
    expect(shownModel()).toContain("GPT-6 Astra")
    expect(await sentWith(store, source, draftId)).toEqual(astra)
  })

  it.each([false, true])(
    "says the chat cannot be reopened on the picker, uncertain %s",
    async (uncertain) => {
      const { store, source } = await conversation()
      source.setModel = async () => {
        throw new WorkspaceModelError("unavailable", uncertain, {
          code: "conversation_configuration_changed",
          message: "changed",
        })
      }
      await act(async () => {
        store.dispatch(chooseModel({ sessionId: "a", model: astra }))
        await store.dispatch(
          sendMessage({ sessionId: "a", text: "next", initiator: "person" }),
        )
      })
      expect(pickerSays()).toBe("This chat can’t be reopened.")
      expect(pickerWarns()).toBe(true)
      expect(composerSaysNothing()).toBe(true)
    },
  )

  it("removes a waiting message and names the captured model on a raced retry", async () => {
    const { store, source } = await conversation()
    await act(async () => {
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 2,
          activity: { label: "Working", since: 1 },
        },
      })
      store.dispatch(chooseModel({ sessionId: "a", model: astra }))
      await store.dispatch(
        sendMessage({ sessionId: "a", text: "later", initiator: "person" }),
      )
    })
    const waiting = host.querySelector("[data-waiting-model]")
    expect(waiting?.textContent).toContain("Waiting for this turn to finish")
    await act(async () => waiting?.querySelector("button")?.click())
    expect(host.querySelector("[data-waiting-model]")).toBeNull()
    source.refuse("send", "not-supported", {
      code: "selection_changed",
      message: "changed",
    })
    await act(async () => {
      source.emit({
        kind: "transcript",
        transcript: { ...emptyTranscript("a"), revision: 3 },
      })
      await store.dispatch(
        sendMessage({ sessionId: "a", text: "next", initiator: "person" }),
      )
    })
    expect(host.querySelector(".workspace-unsent-why")?.textContent).toBe(
      "The model changed in another window",
    )
    expect(host.querySelector("[data-unsent-retry]")?.textContent).toBe(
      "Send on GPT-6 Astra",
    )
    expect(pickerSays()).toBe("The model changed in another window.")
  })

  it("offers Retry without promising the old team profile's model", async () => {
    const index = testIndex()
    const source = fakeSource({
      ...index,
      channels: index.channels.map((channel) =>
        channel.id === "desktop"
          ? { ...channel, owner: { kind: "group", id: "g_team" } }
          : channel,
      ),
    })
    source.profiles = async () => ({
      profiles: [
        {
          id: "review",
          name: "Review",
          agent: "codex",
          model: astra.modelId,
          access: "ask",
        },
      ],
      bound: "review",
    })
    const { store } = await conversation(source)
    source.refuse("send", "not-supported", {
      code: "selection_changed",
      message: "changed",
    })
    await act(async () => {
      await store.dispatch(
        sendMessage({ sessionId: "a", text: "Review", initiator: "person" }),
      )
    })
    expect(host.querySelector("[data-unsent-retry]")?.textContent).toBe("Retry")
  })

  it("says nothing of an access pick on its way or held for the turn's end, only the shield shows it", async () => {
    const { store } = await conversation()
    const shield = () => host.querySelector('[data-slot="composer-access-mode"]')
    await act(async () => {
      store.dispatch(workspaceActions.accessChanging({ sessionId: "a", mode: "full" }))
    })
    expect(shield()?.getAttribute("data-tooltip")).toBe("Access")
    await act(async () => {
      store.dispatch(
        workspaceActions.accessRefused({
          sessionId: "a",
          mode: "full",
          reason: "unavailable",
          code: "turn_running",
          requeue: true,
        }),
      )
    })
    expect(shield()?.getAttribute("data-tooltip")).toBe("Access")
    expect(shield()?.hasAttribute("data-attention")).toBe(false)
    expect(composerSaysNothing()).toBe(true)
    expect(store.getState().workspace.accessChoices.a?.state).toBe("pending")
  })
  it("sends while the source still has to settle a model change it holds: the send settles it", async () => {
    const { store, source } = await conversation()
    await act(async () => {
      store.dispatch(
        workspaceActions.transcriptLoaded({
          transcript: {
            sessionId: "a",
            messages: [],
            activity: null,
            approvals: [],
            revision: 50,
            modelControl: {
              pending: {
                requestId: "elsewhere",
                requestedModel: astra.modelId,
                status: "recovery_required",
              },
            },
          },
        }),
      )
      store.dispatch(setComposerText({ sessionId: "a", text: "next" }))
    })
    expect(composerSaysNothing()).toBe(true)
    // The picker says the send checks it, since the send may run on that model.
    expect(pickerSays()).toBe(
      "The change to GPT-6 Astra isn’t confirmed. Sending checks it first.",
    )
    expect(pickerWarns()).toBe(true)
    const send = host.querySelector<HTMLButtonElement>('button[aria-label="Send"]')
    expect(send?.disabled).toBe(false)
    await act(async () => send?.click())
    await settle()
    expect(source.calls.filter((call) => call[0] === "send")).toHaveLength(1)
    expect(store.getState().workspace.composerText.a).toBeUndefined()
  })

  it("does not send an older render after a same-task edit", async () => {
    const { store, source } = await conversation()
    await act(async () => {
      store.dispatch(setComposerText({ sessionId: "a", text: "Rendered text" }))
    })
    const send = host.querySelector<HTMLButtonElement>('button[aria-label="Send"]')
    expect(send?.disabled).toBe(false)
    await act(async () => {
      store.dispatch(setComposerText({ sessionId: "a", text: "Newer text" }))
      send?.click()
    })
    expect(source.calls.filter(([name]) => name === "send")).toEqual([])
    expect(store.getState().workspace.outbox.a).toBeUndefined()
    expect(store.getState().workspace.composerText.a?.text).toBe("Newer text")
    expect((field() as HTMLTextAreaElement | null)?.value).toBe("Newer text")
  })

  it.each(["text", "attachment"])(
    "refuses a stale %s Send when a new attachment was not rendered",
    async (kind) => {
      const { store, source } = await conversation()
      const image = (id: string) => ({
        id,
        kind: "image" as const,
        name: `${id}.png`,
        mimeType: "image/png",
        size: 1,
        url: `blob:${id}`,
      })
      await act(async () => {
        if (kind === "text")
          store.dispatch(setComposerText({ sessionId: "a", text: "Visible text" }))
        else
          store.dispatch(
            workspaceActions.composerImagesAdded({
              sessionId: "a",
              images: [image("visible")],
            }),
          )
      })
      const send = host.querySelector<HTMLButtonElement>('button[aria-label="Send"]')
      expect(send?.disabled).toBe(false)
      await act(async () => {
        store.dispatch(
          workspaceActions.composerImagesAdded({
            sessionId: "a",
            images: [image("new")],
          }),
        )
        send?.click()
      })
      expect(source.calls.filter(([name]) => name === "send")).toEqual([])
      expect(store.getState().workspace.outbox.a).toBeUndefined()
      expect(store.getState().workspace.composerImages.a).toEqual(
        kind === "text" ? [image("new")] : [image("visible"), image("new")],
      )
    },
  )
})

describe("a new session's home in a pane", () => {
  it("holds its one composer in the dock's box, the box a conversation's composer sits in", async () => {
    const store = testStore()
    await store.dispatch(loadWorkspace())
    await settle()
    const draftId = store.dispatch(newSession())
    if (!draftId) throw new Error("no draft")
    await mount(store, <PaneHome sessionId={draftId} onSend={() => {}} />)
    // Which shape it takes is the pane's container query (`conversation.css`),
    // which a DOM without layout cannot run: where a small pane docks this box,
    // and that the draft and caret survive, `responsive.mjs --only home-shape`
    // measures in a browser.
    expect(host.querySelectorAll(".desktop-composer")).toHaveLength(1)
    expect(
      host.querySelector(".desktop-home .workspace-dock > .desktop-composer"),
    ).not.toBeNull()
  })
})

describe("a new session's home greets by the hour of the window's clock", () => {
  const at = (hour: number) => new Date(2026, 8, 29, hour, 0).getTime()
  const greeting = () => host.querySelector(".desktop-greeting")?.textContent

  it("says good morning in the morning, and asks if it is late only at night", async () => {
    const store = testStore(fakeSource())
    await store.dispatch(loadWorkspace())
    for (const [hour, said] of [
      [9, "Good morning"],
      [23, "Working late?"],
    ] as const) {
      await act(async () =>
        root.render(
          <Provider store={store}>
            <ClockProvider now={() => at(hour)} elapsed={() => at(hour)}>
              <PaneHome sessionId="a" onSend={() => {}} />
            </ClockProvider>
          </Provider>,
        ),
      )
      expect(greeting()).toBe(said)
    }
  })
})

describe("a pane's composer offers Stop while the agent is at work", () => {
  const button = () => host.querySelector<HTMLButtonElement>(".desktop-send")
  const atWork = (change: Partial<Transcript>, revision = 2): Transcript => ({
    ...emptyTranscript("a"),
    revision,
    ...change,
  })
  async function show(source: FakeSource, transcript: Transcript) {
    await act(async () => {
      source.transcripts.set("a", transcript)
      source.emit({ kind: "transcript", transcript })
      await settle()
    })
  }

  it("turns Send into Stop for a running turn, asks the source once, and turns back when it ends", async () => {
    const { store, source } = await conversation()
    await act(async () => {
      store.dispatch(openSession({ sessionId: "a" }))
    })
    expect(button()?.getAttribute("aria-label")).toBe("Send")
    await show(source, atWork({ activity: { label: "Running cargo test", since: 1 } }))
    expect(button()?.getAttribute("aria-label")).toBe("Stop")
    // Stop needs no draft: it is pressable with the field empty.
    expect(button()?.disabled).toBe(false)
    await act(async () => {
      button()?.click()
      await settle()
    })
    expect(source.calls.filter((call) => call[0] === "stop")).toEqual([
      ["stop", "a", "person"],
    ])
    expect(button()?.getAttribute("aria-label")).toBe("Send")
  })

  it("offers Stop when the view left a review out and the turn still runs", async () => {
    const { store, source } = await conversation()
    await act(async () => {
      store.dispatch(openSession({ sessionId: "a" }))
    })
    // The gateway's view past its review limit: no approval shown, its
    // notice instead, and the turn's reply still being written.
    await show(
      source,
      atWork({
        interactionNotice:
          "A pending tool review exceeds the display limit; no choices were silently removed.",
        history: { omitted: true, unconfirmed: false },
        messages: [
          { id: "in", role: "user", at: 1, parts: [{ kind: "text", text: "Go" }] },
          {
            id: "out",
            role: "agent",
            at: 2,
            working: true,
            parts: [{ kind: "step", step: "run", label: "cargo test" }],
          },
        ],
      }),
    )
    expect(button()?.getAttribute("aria-label")).toBe("Stop")
  })
})

describe("a chat shared with the person opens in the same view, offering only what the share gives", () => {
  async function guest(
    access: "read" | "comment" | "use" | "ended",
    options?: { ownerName?: string; source?: ReturnType<typeof fakeSource> },
  ) {
    const source = options?.source ?? fakeSource()
    const store = testStore(source)
    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    await settle()
    await act(async () => {
      source.emit({
        kind: "session",
        session: {
          ...summary("g", "desktop", 500, "idle", { revision: 1 }),
          access,
          ...(options?.ownerName === undefined ? {} : { ownerName: options.ownerName }),
        },
      })
      await settle()
    })
    await mount(store, <Conversation sessionId="g" onHeadingVisible={() => {}} />)
    return store
  }
  const offered = () => ({
    field: field()?.getAttribute("placeholder") ?? null,
    model: host.querySelector(".desktop-chip-model") !== null,
    shield: host.querySelector("[data-access-mode]") !== null,
    readOnly: host.querySelector("[data-shared-read-only]") !== null,
    commentOnly: host.querySelector("[data-shared-comment-only]")?.textContent ?? null,
    ended: host.querySelector("[data-shared-ended]") !== null,
  })

  it("keeps a guest out of the person's own chats", async () => {
    const store = await guest("read")
    expect(store.getState().workspace.sessions.g).toBeUndefined()
    expect(store.getState().workspace.guests.g?.access).toBe("read")
  })

  for (const [access, want] of [
    [
      "read",
      {
        field: null,
        model: false,
        shield: false,
        readOnly: true,
        commentOnly: null,
        ended: false,
      },
    ],
    [
      "comment",
      {
        field: "Comment…",
        model: false,
        shield: false,
        readOnly: false,
        commentOnly:
          "You can comment on this chat but not send to it. Ask the owner for use access.",
        ended: false,
      },
    ],
    [
      "use",
      {
        field: "Reply…",
        model: false,
        shield: false,
        readOnly: false,
        commentOnly: null,
        ended: false,
      },
    ],
    [
      "ended",
      {
        field: null,
        model: false,
        shield: false,
        readOnly: false,
        commentOnly: null,
        ended: true,
      },
    ],
  ] as const)
    it(`shared to ${access}`, async () => {
      await guest(access)
      expect(offered()).toEqual(want)
    })

  it("names the owner in the comment-only note before typing", async () => {
    await guest("comment", { ownerName: "Alice" })
    const note = host.querySelector("[data-shared-comment-only]")
    expect(note?.textContent).toBe(
      "You can comment on this chat but not send to it. Ask Alice for use access.",
    )
    expect(note?.closest('[role="status"][aria-live="polite"]')).not.toBeNull()
  })

  it("falls back to the owner when ownerName is blank or unnamed", async () => {
    await guest("comment", { ownerName: "   " })
    expect(host.querySelector("[data-shared-comment-only]")?.textContent).toBe(
      "You can comment on this chat but not send to it. Ask the owner for use access.",
    )
    await guest("comment", { ownerName: "Unnamed person" })
    expect(host.querySelector("[data-shared-comment-only]")?.textContent).toBe(
      "You can comment on this chat but not send to it. Ask the owner for use access.",
    )
  })

  it("explains a share_comment_only refusal with the owner's name and hides Send again", async () => {
    const source = fakeSource()
    source.send = async () => {
      throw new WorkspaceSourceError("not-supported", undefined, {
        code: "share_comment_only",
        message:
          "You can comment on this chat but not send to it. Ask the owner for use access.",
      })
    }
    const store = await guest("use", { ownerName: "Alice", source })
    await act(async () => {
      await store.dispatch(
        sendMessage({ sessionId: "g", text: "Can you run this?", initiator: "person" }),
      )
      await settle()
    })
    expect(host.querySelector(".workspace-unsent-why")?.textContent).toBe(
      "You can comment on this chat but not send to it. Ask Alice for use access.",
    )
    expect(host.querySelector("[data-unsent-retry]")).toBeNull()

    await mount(store, <WorkspaceSendFailure sessionId="g" />)
    expect(host.textContent).toContain(
      "You can comment on this chat but not send to it. Ask Alice for use access.",
    )
    expect(
      [...host.querySelectorAll("button")].find((b) =>
        b.textContent?.includes("Send again"),
      ),
    ).toBeUndefined()
  })

  it("offers its owner the whole composer", async () => {
    await conversation()
    expect(offered()).toMatchObject({
      model: true,
      readOnly: false,
      commentOnly: null,
    })
  })

  it("[SIDECHAT-003|test|asks-first] asks for a question until something is said, then for a reply", async () => {
    const { store, source } = await conversation()
    expect(offered().field).toBe("Ask something…")
    await sentWith(store, source, "a")
    expect(offered().field).toBe("Reply…")
  })

  it("[SIDECHAT-003|test|asks-first] does not say nothing was said when the history could not be read", async () => {
    const source = fakeSource()
    const empty = source.transcripts.get("a")
    if (!empty) throw new Error("no transcript")
    source.transcripts.set("a", {
      ...empty,
      history: { omitted: true, unconfirmed: true },
    })
    await conversation(source)
    expect(offered().field).toBe("Reply…")
  })
})
