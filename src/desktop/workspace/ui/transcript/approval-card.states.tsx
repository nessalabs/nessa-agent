import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import { useEffect, useState, type ReactNode } from "react"
import { Provider } from "react-redux"
import { ClockProvider } from "../../../../clock"
import { ClipboardProvider } from "../../../../conversation"
import { approve, loadWorkspace, openSession } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import type { WorkspaceFailureReason } from "../../model/failure"
import { emptyTranscript, type Approval } from "../../model/transcript"
import { learnFixtureAgents } from "../../adapters/in-memory/fixture-catalog"
import { fakeSource, settle, testStore, type FakeSource } from "../../testing"
import { ApprovalCard } from "./approval-card"

// The head names the agent as the gateway describes it: Claude, here.
learnFixtureAgents()

const now = 1_700_000_000_000
const sessionId = "b"
const model = { provider: "anthropic", modelId: "claude-opus-5" }
const agentOptions = [
  { id: "deny", label: "Deny", choice: "deny" },
  { id: "always", label: "Always Allow", choice: "always" },
  { id: "once", label: "Allow Once", choice: "once" },
] as const

function asked(change: Partial<Approval> = {}): Approval {
  return {
    id: "review-7",
    command: "pnpm test --filter desktop",
    reason: "",
    origin: { kind: "agent" },
    options: agentOptions,
    ask: "tool",
    ...change,
  }
}

const shell = (command: string) => `mcp__nessa__shell ${JSON.stringify({ command })}`

type Answering = { kind: "held" } | { kind: "refused"; reason: WorkspaceFailureReason }

function Card({ approval, answering }: { approval: Approval; answering?: Answering }) {
  const [store, setStore] = useState<ReturnType<typeof testStore>>()
  useEffect(() => {
    let gone = false
    void (async () => {
      const source: FakeSource = fakeSource()
      const transcript = {
        ...emptyTranscript(sessionId),
        revision: 1,
        approvals: [approval],
      }
      source.transcripts.set(sessionId, transcript)
      const made = testStore(source)
      await made.dispatch(loadWorkspace())
      made.dispatch(openSession({ sessionId }))
      made.dispatch(workspaceActions.transcriptLoaded({ transcript }))
      await settle()
      if (answering?.kind === "held") source.hold("approve")
      if (answering?.kind === "refused") source.refuse("approve", answering.reason)
      if (answering) {
        void made.dispatch(
          approve({
            sessionId,
            approvalId: approval.id,
            scope: "once",
            initiator: "person",
            optionId: "once",
          }),
        )
        await settle(20)
      }
      if (!gone) setStore(made)
    })()
    return () => {
      gone = true
    }
  }, [approval, answering])
  if (!store) return null
  return (
    <Provider store={store}>
      <ClockProvider now={() => now} elapsed={() => now}>
        <ClipboardProvider write={(text) => navigator.clipboard.writeText(text)}>
          <ApprovalCard sessionId={sessionId} approval={approval} model={model} />
        </ClipboardProvider>
      </ClockProvider>
    </Provider>
  )
}

async function shown(canvas: HTMLElement, selector: string): Promise<HTMLElement> {
  for (let tries = 0; tries < 100; tries++) {
    const found = canvas.querySelector<HTMLElement>(selector)
    if (found) return found
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error(`${selector} never appeared`)
}

const buttons = (canvas: HTMLElement) => [
  ...canvas.querySelectorAll<HTMLButtonElement>(
    ".workspace-approval button.workspace-button",
  ),
]

function state(
  approval: Approval,
  extra: {
    tags?: string[]
    answering?: Answering
    play?: (context: PlayContext) => Promise<void>
  } = {},
): State {
  return {
    tags: extra.tags,
    render: (): ReactNode => <Card approval={approval} answering={extra.answering} />,
    play: async (context) => {
      await shown(context.canvas, ".workspace-approval")
      await extra.play?.(context)
    },
  }
}

export default {
  title: "Transcript/Approval card",
  widths: [320, 480, 720],
  tags: ["approval"],
} satisfies Feature

export const PlainCommand = state(asked(), {
  play: async ({ canvas, check }) => {
    const once = await shown(canvas, ".workspace-approval-once")
    check(
      "Allow once is offered and can be pressed",
      !(once as HTMLButtonElement).disabled,
    )
  },
})

export const ScriptWithSites = state(
  asked({
    command: shell(
      "git fetch origin main && git rebase origin/main && curl -s https://api.github.com/repos/nessalabs/nessa-agent | head -c 200",
    ),
  }),
  {
    tags: ["gist"],
    play: async ({ canvas, check }) => {
      const gist = await shown(canvas, ".workspace-approval-gist")
      check(
        "Names the site it reaches",
        gist.textContent?.includes("api.github.com") ?? false,
      )
      check("Counts git twice", gist.textContent?.includes("×2") ?? false)
    },
  },
)

export const LongScriptFolded = state(
  asked({
    command: shell(
      [
        "cd crates/nessa-gateway",
        "cargo fmt --check",
        "cargo clippy --all-targets -- -D warnings",
        "cargo test -p nessa-gateway",
        "cargo test -p nessa-server",
        "pnpm typecheck",
        "pnpm test",
        "pnpm build",
      ].join(" && "),
    ),
  }),
  {
    tags: ["gist"],
    play: async ({ canvas, check }) => {
      const more = await shown(canvas, ".workspace-approval-disclose")
      check(
        "Folds a long script behind Show All",
        /Show All \d+ Lines/.test(more.textContent ?? ""),
      )
    },
  },
)

export const Deadline = state(
  asked({
    deadline: {
      waitMs: 120_000,
      dueAtMs: now + 102_000,
      effect: "deny",
      reason: "",
      stopsTurn: false,
    },
  }),
  { tags: ["deadline"] },
)

export const DeadlineEnding = state(
  asked({
    deadline: {
      waitMs: 120_000,
      dueAtMs: now + 6_000,
      effect: "deny",
      reason: "",
      stopsTurn: false,
    },
  }),
  {
    tags: ["deadline"],
    play: async ({ canvas, check }) => {
      const timer = await shown(canvas, ".workspace-approval-deadline")
      check(
        "Says what happens in the last seconds",
        timer.textContent?.includes("Denies in 6s") ?? false,
      )
    },
  },
)

export const ReviewLoading = state(
  asked({ command: "mcp__nessa__shell", loading: "reading" }),
  {
    tags: ["loading"],
    play: async ({ canvas, check }) => {
      check(
        "No answer before the review is read",
        buttons(canvas).every((button) => button.disabled),
      )
    },
  },
)

export const ReviewFailedToLoad = state(
  asked({ command: "mcp__nessa__shell", loading: "failed" }),
  {
    tags: ["loading"],
    play: async ({ canvas, check }) => {
      const retry = await shown(canvas, ".workspace-approval-retry")
      check("Offers Try again", retry.textContent === "Try again")
    },
  },
)

export const Answering = state(asked(), {
  answering: { kind: "held" },
  tags: ["answer"],
  play: async ({ canvas, check }) => {
    await new Promise((resolve) => setTimeout(resolve, 50))
    check(
      "Buttons rest while the answer is on its way",
      buttons(canvas).every((button) => button.disabled),
    )
  },
})

export const AnswerRefused = state(asked(), {
  answering: { kind: "refused", reason: "not-waiting" },
  tags: ["answer"],
  play: async ({ canvas, check }) => {
    const failure = await shown(canvas, ".workspace-approval-failure")
    check("Says why the answer was refused", (failure.textContent ?? "").length > 0)
  },
})

export const AppTool = state(
  asked({
    origin: { kind: "app", server: "linear", tool: "create_issue" },
    command: JSON.stringify({ title: "Fix Safari export button", team: "Desktop" }),
    reason: "Creates an issue in Linear for the export bug.",
    options: [agentOptions[0], agentOptions[2]],
  }),
  { tags: ["app"] },
)

export const AppMessage = state(
  asked({
    origin: { kind: "app", server: "calendar", tool: "send_message" },
    ask: "message",
    command: "Can we move our sync to 3 pm? The build review ran long.",
    reason: "Sends a message in this chat as you.",
    options: [agentOptions[0], agentOptions[2]],
  }),
  { tags: ["app"] },
)
