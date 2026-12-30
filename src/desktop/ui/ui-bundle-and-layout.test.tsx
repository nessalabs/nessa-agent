// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { combineReducers, configureStore } from "@reduxjs/toolkit"
import { afterEach, expect, it, vi } from "vitest"
import { issuesReducer } from "../issues"
import type { ProjectTab } from "../issues/model/project-tabs"
import { TabStrip } from "../issues/ui/tab-strip"
import type { ComposerModel } from "../model/composer-options"
import { workspaceReducer } from "../workspace"
import { fakeSource, testStore } from "../workspace/testing"
import { WorkspacePanel } from "../workspace/ui/chrome/right-panel"
import { ComposerModelPicker } from "./catalogue-model-picker"

const mounted: { root: Root; host: HTMLElement }[] = []

afterEach(async () => {
  for (const { root, host } of mounted.splice(0)) {
    await act(async () => root.unmount())
    host.remove()
  }
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

it("[UIBUNDLE-001|unit|desktop-markdown-decoupled-from-message-markdown] decouples agent-markdown.tsx from MessageMarkdown and FilePreviewMarkdown", () => {
  const agentMarkdown = readFileSync("src/conversation/ui/agent-markdown.tsx", "utf8")
  expect(agentMarkdown).not.toContain("@nessa-ui/react/message-markdown")
  expect(agentMarkdown).not.toContain(
    "@nessa-ui/react/file-preview/file-preview-markdown",
  )
  expect(agentMarkdown).toContain("@nessa-ui/react/reply-markdown")

  const messageMarkdown = readFileSync(
    "src/conversation/ui/agent-message-markdown.tsx",
    "utf8",
  )
  expect(messageMarkdown).toContain("@nessa-ui/react/message-markdown")

  const fileRenderers = readFileSync(
    "src/conversation/ui/agent-file-renderers.tsx",
    "utf8",
  )
  expect(fileRenderers).toContain("@nessa-ui/react/file-preview/file-preview-markdown")
})

it("[UIBUNDLE-002|unit|model-picker-lazy-loads-popover-on-open] renders a lightweight closed trigger at startup and lazy-loads ModelLevelPicker on click", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const source = readFileSync("src/desktop/ui/catalogue-model-picker.tsx", "utf8")
  expect(source).not.toMatch(/import\s*\{[^}]*\bModelLevelPicker\b[^}]*\}\s*from/)
  expect(source).toContain('import("@nessa-ui/react/model-level-picker")')

  const models: ComposerModel[] = [
    {
      provider: "anthropic",
      modelId: "claude-sonnet",
      displayName: "Claude Sonnet",
      fastMode: true,
      maxContextWindowTokens: 200_000,
      reasoning: {
        effortLevels: ["low", "high"],
        startLevels: ["low", "high"],
      },
    },
  ]

  const host = document.createElement("div")
  document.body.appendChild(host)
  const root = createRoot(host)
  mounted.push({ root, host })

  await act(async () => {
    root.render(
      <ComposerModelPicker
        models={models}
        value={{ provider: "anthropic", modelId: "claude-sonnet" }}
        thinking="high"
        onThinkingChange={() => {}}
        fast={{ pressed: true, onPressedChange: () => {} }}
        className="test-picker"
        side="top"
        align="end"
      />,
    )
  })

  const trigger = host.querySelector<HTMLButtonElement>(
    '[data-slot="model-level-picker-trigger"]',
  )
  expect(trigger).not.toBeNull()
  expect(trigger?.textContent).toContain("Sonnet")
  expect(trigger?.textContent).toContain("High")
  expect(
    trigger?.querySelector('[data-slot="model-level-picker-trigger-fast"]'),
  ).not.toBeNull()
  expect(document.querySelector('[data-slot="model-level-picker"]')).toBeNull()

  await act(async () => {
    trigger?.click()
  })
  await vi.waitFor(() => {
    expect(document.querySelector('[data-slot="model-level-picker"]')).not.toBeNull()
  })
})

it("[UILAYOUT-001|unit|closed-right-panel-parks-without-overflow] parks closed WorkspacePanel and clears offscreen displacement in CSS", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const css = readFileSync("src/desktop/workspace/ui/chrome/right-panel.css", "utf8")
  expect(css).toMatch(
    /\.workspace\[data-panel="closed"\]\s+\.workspace-panel\[data-parked\]\s*\{[^}]*transform:\s*none/s,
  )

  const store = testStore(fakeSource())
  const host = document.createElement("div")
  document.body.appendChild(host)
  const root = createRoot(host)
  mounted.push({ root, host })

  await act(async () => {
    root.render(
      <Provider store={store}>
        <WorkspacePanel
          open={false}
          maximized={false}
          hidden={false}
          width={360}
          onDragStart={() => {}}
          onDragMove={() => {}}
        />
      </Provider>,
    )
  })

  const panel = host.querySelector<HTMLElement>("#workspace-panel")
  expect(panel).not.toBeNull()
  expect(panel?.hasAttribute("data-parked")).toBe(true)

  await act(async () => {
    root.render(
      <Provider store={store}>
        <WorkspacePanel
          open={true}
          maximized={false}
          hidden={false}
          width={360}
          onDragStart={() => {}}
          onDragMove={() => {}}
        />
      </Provider>,
    )
  })

  expect(panel?.hasAttribute("data-parked")).toBe(false)
})

it("[UILAYOUT-002|unit|tab-strip-cancels-pending-focus-frame] cancels pending post-close focus rAF on unmount or subsequent close", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const originalScrollIntoView = HTMLElement.prototype.scrollIntoView
  HTMLElement.prototype.scrollIntoView = vi.fn()
  try {
    const store = configureStore({
      reducer: combineReducers({ workspace: workspaceReducer, issues: issuesReducer }),
      middleware: (getDefaultMiddleware) =>
        getDefaultMiddleware({
          thunk: { extraArgument: { newId: () => "draft-1" } },
        }),
    })
    const tabs: readonly ProjectTab[] = [
      { id: "tab-1", kind: "chat", sessionId: "chat-1" },
      { id: "tab-2", kind: "chat", sessionId: "chat-2" },
    ]
    const cancelled: number[] = []
    let nextId = 100
    const queued = new Map<number, FrameRequestCallback>()
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
      const id = ++nextId
      queued.set(id, cb)
      return id
    })
    vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => {
      cancelled.push(id)
      queued.delete(id)
    })

    const host = document.createElement("div")
    document.body.appendChild(host)
    const root = createRoot(host)
    mounted.push({ root, host })

    await act(async () => {
      root.render(
        <Provider store={store}>
          <TabStrip
            project="proj-1"
            tabs={tabs}
            all={tabs}
            held={new Map()}
            front="tab-1"
            parking={{ parked: [], front: null }}
            favicons={new Map()}
            pages={new Map()}
            pageDrawn={true}
            prepareFront={() => {}}
            closeChord="⌘W"
          />
        </Provider>,
      )
    })

    const tabEl = host.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
    expect(tabEl).not.toBeNull()
    await act(async () => {
      tabEl?.focus()
    })
    const closeBtn = host.querySelector<HTMLButtonElement>('button[aria-label^="Close "]')
    expect(closeBtn).not.toBeNull()
    const beforeIds = new Set(queued.keys())
    await act(async () => {
      closeBtn?.click()
    })
    const addedIds = [...queued.keys()].filter((id) => !beforeIds.has(id))
    expect(addedIds.length).toBeGreaterThan(0)

    await act(async () => {
      root.unmount()
    })
    for (const id of addedIds) {
      expect(cancelled).toContain(id)
    }
  } finally {
    HTMLElement.prototype.scrollIntoView = originalScrollIntoView
  }
})

it("[UIBUNDLE-004|unit|nessa-ui-revision-bumped-and-bundle-budget-green] pins merged nessa_ui revision and loads document-editor.css lazily on artifact surfaces", () => {
  const revision = readFileSync("nessa-ui-revision", "utf8").trim()
  expect(revision).toBe("55c0192bff0cf5e04dcbe3e31655b3226ffe4ffd")

  const desktopStyles = readFileSync("src/desktop/styles.css", "utf8")
  const panelStyles = readFileSync("src/styles.css", "utf8")
  expect(desktopStyles).not.toContain("document-editor.css")
  expect(panelStyles).not.toContain("document-editor.css")

  const artifactDocument = readFileSync(
    "src/desktop/workspace/ui/artifacts/artifact-document.tsx",
    "utf8",
  )
  expect(artifactDocument).toContain('import "@nessa-ui/react/document-editor.css"')
})
