// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { loadWorkspace } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { emptyTranscript, type Transcript } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { Conversation } from "./conversation"

const counts = vi.hoisted(() => ({ composer: 0, transcript: 0 }))

vi.mock("../../../ui/composer", async (load) => {
  const real = await load<typeof import("../../../ui/composer")>()
  return {
    ...real,
    Composer: (props: Parameters<typeof real.Composer>[0]) => {
      counts.composer += 1
      return real.Composer(props)
    },
  }
})

vi.mock("../transcript/transcript", async (load) => {
  const { memo, createElement } = await import("react")
  const real = await load<typeof import("../transcript/transcript")>()
  return {
    ...real,
    Transcript: memo(function CountedTranscript(
      props: Parameters<typeof real.Transcript>[0],
    ) {
      counts.transcript += 1
      return createElement(real.Transcript, props)
    }),
  }
})

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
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
  counts.composer = 0
  counts.transcript = 0
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

function streamingTranscript(
  base: Transcript,
  revision: number,
  text: string,
  overrides: Partial<Transcript> = {},
): Transcript {
  return {
    ...base,
    revision,
    messages: [
      {
        id: "reply",
        role: "agent",
        at: 1,
        working: true,
        parts: [{ kind: "text", text }],
      },
    ],
    model: { provider: "openai", modelId: "gpt-5.4" },
    modelControl: {
      effect: "nextTurn",
      pending: {
        requestId: "req-1",
        requestedModel: "gpt-5.4",
        status: "changing",
      },
    },
    runtime: {
      workspace: "/tmp/project",
      modelName: "GPT-5.4",
      contextWindowTokens: 128_000,
    },
    access: { mode: "ask", modes: ["ask", "auto"] },
    lease: { state: "live", environment: "here" },
    ...overrides,
  }
}

async function mountConversation() {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  await settle()
  const sessionId = Object.keys(store.getState().workspace.sessions)[0]
  if (!sessionId) throw new Error("expected a seeded session")
  const base =
    store.getState().workspace.transcripts[sessionId] ?? emptyTranscript(sessionId)

  await act(async () => {
    store.dispatch(
      workspaceActions.updateReceived({
        update: {
          kind: "transcript",
          transcript: streamingTranscript(base, base.revision + 1, "Initial"),
        },
      }),
    )
  })

  await act(async () => {
    root.render(
      <StrictMode>
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <Conversation sessionId={sessionId} onHeadingVisible={() => {}} />
          </ClockProvider>
        </Provider>
      </StrictMode>,
    )
  })
  counts.composer = 0
  counts.transcript = 0
  return { store, sessionId }
}

describe("desktop composer isolation during streaming", () => {
  it("does not re-render Composer on streaming chunks with unchanged metadata values", async () => {
    const { store, sessionId } = await mountConversation()
    const current = store.getState().workspace.transcripts[sessionId]
    if (!current) throw new Error("expected a held transcript")

    for (const [index, text] of [
      "Initial chunk 1",
      "Initial chunk 1 + 2",
      "Initial chunk 1 + 2 + 3",
    ].entries()) {
      await act(async () => {
        store.dispatch(
          workspaceActions.updateReceived({
            update: {
              kind: "transcript",
              transcript: streamingTranscript(
                current,
                current.revision + index + 1,
                text,
              ),
            },
          }),
        )
      })
    }

    expect(counts.composer).toBe(0)
    const latest = store.getState().workspace.transcripts[sessionId]?.messages[0]
    expect(latest?.parts[0]).toEqual({ kind: "text", text: "Initial chunk 1 + 2 + 3" })
  })

  it("re-renders Composer when model or modelControl actually changes", async () => {
    const { store, sessionId } = await mountConversation()
    const current = store.getState().workspace.transcripts[sessionId]
    if (!current) throw new Error("expected a held transcript")

    await act(async () => {
      store.dispatch(
        workspaceActions.updateReceived({
          update: {
            kind: "transcript",
            transcript: streamingTranscript(current, current.revision + 1, "Updated", {
              modelControl: { effect: "nextTurn" },
            }),
          },
        }),
      )
    })

    expect(counts.composer).toBeGreaterThan(0)
  })

  it("does not re-render Transcript while typing in Composer", async () => {
    await mountConversation()
    const field = host.querySelector<HTMLTextAreaElement>('[aria-label="Message"]')
    expect(field).not.toBeNull()
    const setValue = Object.getOwnPropertyDescriptor(
      HTMLTextAreaElement.prototype,
      "value",
    )?.set

    for (const text of ["h", "he", "hel", "hell", "hello"]) {
      await act(async () => {
        setValue?.call(field, text)
        field?.dispatchEvent(new Event("input", { bubbles: true }))
      })
    }

    expect(counts.composer).toBeGreaterThan(0)
    expect(counts.transcript).toBe(0)
  })
})
