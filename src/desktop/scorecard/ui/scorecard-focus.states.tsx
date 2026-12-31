import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import { useState, type ReactNode } from "react"
import { ClockProvider } from "../../../clock"
import { ClipboardProvider } from "../../../conversation"
import type { ScorecardSource } from "../application/ports"
import type { ScorecardTab, Standing } from "../model/scorecard"
import {
  finished,
  longCalls,
  needsOk,
  sampleNow,
  sampleScorecard,
  stuck,
  veryLong,
} from "../testing"
import { ScorecardFocus } from "./scorecard-focus"
import { ScorecardRow } from "./scorecard-row"
import "../../workspace/ui/chrome/chat-context.css"

export default {
  title: "Chats/Scorecard",
  about:
    "How a chat stands, its tool calls, rules and steers. The components take a source; nothing in the app shows them yet.",
  widths: [1280, 700, 420],
} satisfies Feature

const nothing = () => {}

function Stage({ children }: { children: (container: HTMLElement) => ReactNode }) {
  const [container, setContainer] = useState<HTMLElement | null>(null)
  return (
    <div ref={setContainer} style={{ position: "relative", height: 640 }}>
      {container && children(container)}
    </div>
  )
}

function showing(source: ScorecardSource, openOn: ScorecardTab = "overview"): State {
  return {
    render: () => (
      <ClockProvider now={() => sampleNow} elapsed={() => 0}>
        <ClipboardProvider write={async () => {}}>
          <Stage>
            {(container) => (
              <ScorecardFocus
                source={source}
                sessionId="chat"
                chatTitle="Split panes for the chat workspace"
                projectName="desktop-app"
                at={undefined}
                container={container}
                openOn={openOn}
                agents={[
                  { id: "claude", name: "Claude Opus 5" },
                  { id: "codex", name: "Codex" },
                ]}
                steersCommand={(ids) => `steers ${ids.join(" ")}`}
                onClose={nothing}
                onBackToChat={nothing}
                onShowInChat={nothing}
                onOpenChanges={nothing}
                onOpenRules={nothing}
                onOpenChat={nothing}
              />
            )}
          </Stage>
        </ClipboardProvider>
      </ClockProvider>
    ),
  }
}

const pressing = (state: State, ...selectors: readonly string[]): State => ({
  ...state,
  play: async ({ find }: PlayContext) => {
    for (const selector of selectors) ((await find(selector)) as HTMLElement).click()
  },
})

const never = () => new Promise<never>(() => {})
const unread = async () => ({ ok: false, why: "unanswered" }) as const
const long = sampleScorecard({ overview: veryLong, calls: longCalls })
const standings: readonly Standing[] = [
  { state: "working" },
  { state: "ready", isPushed: null, stillFailing: null },
  { state: "needs_ok", tool: "pnpm test" },
  { state: "needs_answer", question: "Where should the cap live?" },
  { state: "stuck", failedTimes: 3 },
  { state: "stopped" },
]

export const Rows: State = {
  render: () => (
    <div className="chat-context" style={{ width: 320 }}>
      <div className="chat-context-section">
        {standings.map((standing) => (
          <ScorecardRow key={standing.state} standing={standing} onOpen={nothing} />
        ))}
      </div>
    </div>
  ),
}
export const Finished = showing(sampleScorecard())
export const NeedsYourOk = showing(sampleScorecard({ overview: needsOk }))
export const Stuck = showing(sampleScorecard({ overview: stuck }))
export const VeryLong = showing(long)
export const LittleKnown = showing(
  sampleScorecard({
    overview: {
      ...finished,
      standing: { state: "working" },
      tests: null,
      changes: null,
      rules: null,
      costMicros: null,
      time: { totalMs: 9_000, waitedOnYouMs: 0, longestWait: null },
    },
  }),
)
export const ToolCalls = showing(sampleScorecard(), "tools")
export const ManyToolCalls = pressing(
  showing(long, "tools"),
  '[data-section="command"] .scorecard-call',
)
export const NoToolCalls = showing(sampleScorecard({ calls: [] }), "tools")
export const Rules = pressing(
  showing(sampleScorecard(), "rules"),
  "button.scorecard-line",
)
export const NoRules = showing(sampleScorecard({ rules: [] }), "rules")
export const Steers = pressing(
  showing(sampleScorecard(), "steers"),
  ".scorecard-check input",
  ".scorecard-steer > button",
)
export const SendingSteers = pressing(
  showing(sampleScorecard(), "steers"),
  ".scorecard-check input",
  ".scorecard-foot-acts > :last-child",
)
export const NoSteers = showing(sampleScorecard({ steers: [] }), "steers")
export const Looking = showing({ ...sampleScorecard(), overview: never })
export const NotRead = showing({ ...sampleScorecard(), overview: unread })
export const NotReadCalls = showing({ ...sampleScorecard(), tools: unread }, "tools")
