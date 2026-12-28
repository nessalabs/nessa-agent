import type { Feature, State } from "@nessalabs/lightbox"
import { useEffect, useState, type ReactNode } from "react"
import { Provider } from "react-redux"
import { ClockProvider } from "../../../../clock"
import { approve, loadWorkspace, openSession } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { emptyTranscript, type Approval, type StepPart } from "../../model/transcript"
import { fakeSource, settle, testIndex, testStore } from "../../testing"
import { BrowserFoldedLines, BrowserTabAsks } from "./browser-approval"
import { ToolSteps } from "./tool-steps"
import { IconButton } from "../../../ui/icon-button"
import { BrowserNotices } from "../../../browser/browser-notices"
import { noTint, stepTint } from "../../../browser/model/page-tint"
import "../../../browser/browser-view.css"

const sessionId = "b"
let looks = 0

const actAsk: Approval = {
  id: "review-9",
  command: "browser_act",
  reason: "",
  origin: { kind: "app", server: "nessa-agents", tool: "browser_act" },
  options: [
    { id: "allow", label: "Allow once", choice: "once" },
    { id: "allow_app", label: "Always allow using expenses.test", choice: "always" },
    { id: "deny", label: "Deny", choice: "deny" },
  ],
  ask: "tool",
  browser: {
    tool: "browser_act",
    site: "expenses.test",
    sites: [],
    tabs: [],
    tab: "tab-1",
    steps: [{ kind: "click", element: 9, omitted: 0 }],
  },
}

const answered: StepPart[] = [
  {
    kind: "step",
    step: "run",
    label: "browser_act",
    id: "t1",
    status: "completed",
    browser: { tool: "browser_act", answered: "allowed_once", site: "expenses.test" },
  },
  {
    kind: "step",
    step: "run",
    label: "browser_read",
    id: "t2",
    status: "completed",
    browser: { tool: "browser_read", answered: "denied", site: "wiki.test" },
  },
]

function WithStore({
  approvals,
  refused = false,
  children,
}: {
  approvals: Approval[]
  refused?: boolean
  children: ReactNode
}) {
  const [store, setStore] = useState<ReturnType<typeof testStore>>()
  useEffect(() => {
    let gone = false
    void (async () => {
      const index = testIndex()
      const source = fakeSource({
        ...index,
        sessions: index.sessions.map((session) =>
          session.id === sessionId
            ? { ...session, model: { provider: "Atlas", modelId: "model" } }
            : session,
        ),
      })
      const transcript = { ...emptyTranscript(sessionId), revision: 1, approvals }
      source.transcripts.set(sessionId, transcript)
      const made = testStore(source)
      await made.dispatch(loadWorkspace())
      made.dispatch(openSession({ sessionId }))
      made.dispatch(workspaceActions.transcriptLoaded({ transcript }))
      await settle()
      if (refused && approvals[0]) {
        source.refuse("approve", "unavailable")
        void made.dispatch(
          approve({
            sessionId,
            approvalId: approvals[0].id,
            scope: "once",
            initiator: "person",
            optionId: "allow",
            shownIn: "browser-tab",
          }),
        )
        await settle(20)
      }
      if (!gone) setStore(made)
    })()
    return () => {
      gone = true
    }
  }, [approvals, refused])
  if (!store) return null
  return (
    <ClockProvider now={() => 1_700_000_000_000} elapsed={() => (looks += 1_000)}>
      <Provider store={store}>{children}</Provider>
    </ClockProvider>
  )
}

export default {
  title: "Transcript/Browser ask",
  widths: [320, 480, 720],
  tags: ["approval", "browser"],
} satisfies Feature

export const TabBar: State = {
  render: () => (
    <WithStore approvals={[actAsk]}>
      <div className="workspace-browser" style={{ minHeight: 160 }}>
        <div className="workspace-browser-toolbar">
          <IconButton icon="back" label="Back" disabled />
          <IconButton icon="forward" label="Forward" disabled />
        </div>
        <BrowserNotices tint={noTint}>
          <BrowserTabAsks tabId="tab-1" />
        </BrowserNotices>
      </div>
    </WithStore>
  ),
  play: async ({ canvas, check }) => {
    for (let tries = 0; tries < 100; tries++) {
      if (canvas.querySelector(".workspace-browser-ask")) break
      await new Promise((resolve) => setTimeout(resolve, 20))
    }
    const bar = canvas.querySelector(".workspace-browser-ask")
    check(
      "Names the site on the bar",
      bar?.textContent?.includes("expenses.test") ?? false,
    )
    check("Nothing on the bar takes focus", !bar?.contains(document.activeElement))
    const back = canvas.querySelector(".workspace-browser-toolbar button")
    check(
      "Lines up with the toolbar's edge",
      !!bar &&
        !!back &&
        Math.abs(bar.getBoundingClientRect().left - back.getBoundingClientRect().left) <
          1,
    )
    const head = bar?.querySelector(".workspace-browser-ask-head")
    check(
      "Keeps its own text box inside the browser",
      !!head && getComputedStyle(head).paddingLeft === "0px",
    )
  },
}

export const TabBarAnswerRefused: State = {
  render: () => (
    <WithStore approvals={[actAsk]} refused>
      <div className="workspace-browser" style={{ minHeight: 160 }}>
        <div className="workspace-browser-toolbar">
          <IconButton icon="back" label="Back" disabled />
          <IconButton icon="forward" label="Forward" disabled />
        </div>
        <BrowserNotices tint={noTint}>
          <BrowserTabAsks tabId="tab-1" />
        </BrowserNotices>
      </div>
    </WithStore>
  ),
  play: async ({ canvas, check }) => {
    for (let tries = 0; tries < 100; tries++) {
      if (canvas.querySelector(".workspace-browser-ask-failure")) break
      await new Promise((resolve) => setTimeout(resolve, 20))
    }
    const failure = canvas.querySelector(".workspace-browser-ask-failure")
    check("Says why the answer was refused", (failure?.textContent ?? "").length > 0)
  },
}

export const BarOnColoredPages: State = {
  render: () => (
    <WithStore approvals={[actAsk]}>
      {["#751a0c", "#ffffff", "#1a73e8", "#0d1117"].map((color) => (
        <div key={color} className="workspace-browser" style={{ height: 90 }}>
          <BrowserNotices
            tint={stepTint(noTint, {
              kind: "read",
              cause: "clock",
              url: "https://expenses.test/",
              color,
            })}
          >
            <BrowserTabAsks tabId="tab-1" />
          </BrowserNotices>
        </div>
      ))}
    </WithStore>
  ),
}

export const FoldedAfterAnswers: State = {
  render: () => (
    <WithStore approvals={[]}>
      <div className="workspace-transcript" style={{ paddingBlock: 32 }}>
        <div className="workspace-message" data-role="agent">
          <div className="workspace-message-body">
            <ToolSteps steps={answered} settled />
            <BrowserFoldedLines sessionId={sessionId} steps={answered} />
          </div>
        </div>
      </div>
    </WithStore>
  ),
  play: async ({ canvas, check }) => {
    for (let tries = 0; tries < 100; tries++) {
      if (canvas.querySelector(".workspace-approval-folded")) break
      await new Promise((resolve) => setTimeout(resolve, 20))
    }
    check(
      "One line for each answered browser step",
      canvas.querySelectorAll(".workspace-approval-folded").length === 2,
    )
  },
}
