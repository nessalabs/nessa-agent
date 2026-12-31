import type {
  Part,
  ScorecardOverview,
  ScorecardRule,
  SteerAsk,
  SteerList,
  SteerSend,
  ToolAsk,
  ToolGroup,
  ToolRun,
  ToolSection,
  ToolSectionId,
} from "../model/scorecard"
import type { Refusal } from "../model/latest"

export type Answer<T> =
  { readonly ok: true; readonly value: T } | { readonly ok: false; readonly why: Refusal }

export interface ScorecardSource {
  overview(sessionId: string): Promise<Answer<ScorecardOverview>>
  tools(sessionId: string, ask: ToolAsk): Promise<Answer<readonly ToolSection[]>>
  moreTools(
    sessionId: string,
    ask: ToolAsk,
    section: ToolSectionId,
    cursor: string,
  ): Promise<Answer<Part<ToolGroup>>>
  runs(
    sessionId: string,
    groupKey: string,
    cursor?: string,
  ): Promise<Answer<Part<ToolRun>>>
  rules(sessionId: string): Promise<Answer<readonly ScorecardRule[]>>
  steers(sessionId: string, ask: SteerAsk, cursor?: string): Promise<Answer<SteerList>>
  send(
    sessionId: string,
    send: SteerSend,
  ): Promise<Answer<{ readonly sessionId: string }>>
}

export const unanswered = { ok: false, why: "unanswered" } as const
