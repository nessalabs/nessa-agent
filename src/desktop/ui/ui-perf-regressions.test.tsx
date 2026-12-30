// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { act, useContext, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import {
  combineReducers,
  configureStore,
  createListenerMiddleware,
} from "@reduxjs/toolkit"
import { afterEach, expect, it, vi } from "vitest"
import {
  GithubFeedContext,
  GithubFeedProvider,
} from "../github-issues/ui/github-issues-context"
import { issuesReducer } from "../issues"
import {
  GithubContext,
  GithubProvider,
  McpServersContext,
  McpServersProvider,
} from "../settings/ui/settings-wiring"
import { watchUnconfirmedAnswers } from "../workspace/adapters/store/commands"
import { workspaceReducer } from "../workspace"
import { AgentProse } from "../workspace/ui/transcript/rich-text"

const mounted: { root: Root; host: HTMLElement }[] = []

afterEach(async () => {
  for (const { root, host } of mounted.splice(0)) {
    await act(async () => root.unmount())
    host.remove()
  }
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

it("[UIPERF-005|unit|preview-fixtures-valid-and-responsive] keeps preview fixtures valid, responsive at 390px, and free of Redux listenerMiddleware serialization errors", () => {
  const messagesPreview = readFileSync("src/messages-preview.tsx", "utf8")
  expect(messagesPreview).not.toContain("conversationId:")
  expect(messagesPreview).toContain("sessionId: item.id")
  expect(messagesPreview).toContain('sessionId: "reading"')

  const transcriptPreview = readFileSync("src/transcript-preview.tsx", "utf8")
  expect(transcriptPreview).not.toMatch(/(?<![a-z-])w-\[420px\]/)
  expect(transcriptPreview).toContain("w-full max-w-[420px]")

  const sharesPreview = readFileSync("src/desktop/shares/fixture/preview.tsx", "utf8")
  const issuesPreview = readFileSync("src/desktop/issues/fixture/preview.tsx", "utf8")
  expect(sharesPreview).toContain("createListenerMiddleware")
  expect(issuesPreview).toContain("createListenerMiddleware")

  const errorSpy = vi.spyOn(console, "error").mockImplementation(() => {})
  const listener = createListenerMiddleware()
  const store = configureStore({
    reducer: combineReducers({ workspace: workspaceReducer, issues: issuesReducer }),
    middleware: (getDefaultMiddleware) =>
      getDefaultMiddleware().prepend(listener.middleware),
  })
  const stop = watchUnconfirmedAnswers(
    store as unknown as Parameters<typeof watchUnconfirmedAnswers>[0],
    () => {},
  )
  stop()
  expect(errorSpy).not.toHaveBeenCalled()
})

it("[UIPERF-006|unit|non-streaming-prose-skips-pacer-and-context-memoized] memoizes settings/github context values and avoids streaming frames for non-streaming AgentProse", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const seenMcp: unknown[] = []
  const seenGithub: unknown[] = []
  const seenFeed: unknown[] = []
  let rerender!: () => void

  function Probe() {
    seenMcp.push(useContext(McpServersContext))
    seenGithub.push(useContext(GithubContext))
    seenFeed.push(useContext(GithubFeedContext))
    return null
  }

  function Harness() {
    const [, setTick] = useState(0)
    rerender = () => setTick((n) => n + 1)
    return (
      <McpServersProvider gateway={undefined}>
        <GithubProvider gateway={undefined}>
          <GithubFeedProvider gateway={undefined}>
            <Probe />
          </GithubFeedProvider>
        </GithubProvider>
      </McpServersProvider>
    )
  }

  const host = document.createElement("div")
  document.body.appendChild(host)
  const root = createRoot(host)
  mounted.push({ root, host })
  await act(async () => root.render(<Harness />))
  await act(async () => rerender())

  expect(seenMcp).toHaveLength(2)
  expect(seenMcp[0]).toBe(seenMcp[1])
  expect(seenGithub[0]).toBe(seenGithub[1])
  expect(seenFeed[0]).toBe(seenFeed[1])

  const rafSpy = vi.fn(() => 1)
  vi.stubGlobal("requestAnimationFrame", rafSpy)
  vi.stubGlobal("cancelAnimationFrame", () => {})
  const proseHost = document.createElement("div")
  document.body.appendChild(proseHost)
  const proseRoot = createRoot(proseHost)
  mounted.push({ root: proseRoot, host: proseHost })
  await act(async () =>
    proseRoot.render(<AgentProse text="Static historical reply" streaming={false} />),
  )
  expect(proseHost.textContent).toContain("Static historical reply")
  expect(rafSpy).not.toHaveBeenCalled()
})
