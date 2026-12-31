import type {
  After,
  Part,
  ScorecardOverview,
  ScorecardRule,
  Steer,
  SteerAsk,
  SteerSend,
  ToolAsk,
  ToolGroup,
  ToolRun,
  ToolSection,
  ToolSectionId,
} from "../model/scorecard"
import type { Refusal } from "../model/latest"

export type Answer<T, Why = Refusal> =
  { readonly ok: true; readonly value: T } | { readonly ok: false; readonly why: Why }

export type NextPart<T> = Answer<Part<T>, Refusal | "moved">

export interface ScorecardSource {
  overview(sessionId: string): Promise<Answer<ScorecardOverview>>
  tools(
    sessionId: string,
    ask: ToolAsk,
    limit: number,
  ): Promise<Answer<readonly ToolSection[]>>
  moreTools(
    sessionId: string,
    ask: ToolAsk,
    section: ToolSectionId,
    after: After,
  ): Promise<NextPart<ToolGroup>>
  runs(sessionId: string, groupKey: string, limit: number): Promise<Answer<Part<ToolRun>>>
  moreRuns(sessionId: string, groupKey: string, after: After): Promise<NextPart<ToolRun>>
  rules(sessionId: string): Promise<Answer<readonly ScorecardRule[]>>
  steers(sessionId: string, ask: SteerAsk, limit: number): Promise<Answer<Part<Steer>>>
  moreSteers(sessionId: string, ask: SteerAsk, after: After): Promise<NextPart<Steer>>
  send(
    sessionId: string,
    send: SteerSend,
  ): Promise<Answer<{ readonly sessionId: string }>>
}

export const unanswered = { ok: false, why: "unanswered" } as const
