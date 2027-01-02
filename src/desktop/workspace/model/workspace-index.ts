import type { Viewer } from "./viewer"

import {
  agentChoice,
  agentChoices,
  type AgentId,
} from "../../../onboarding/model/onboarding"
import type { ChatPlace } from "./chat-place"
import type { AccessMode } from "./access"
import type { TranscriptQuestion } from "./transcript"
import {
  agentForProvider,
  defaultComposerModel,
  listedModel,
  type ComposerModel,
} from "../../model/composer-options"

export interface Section {
  readonly id: string
  readonly name: string
  readonly gatewayId?: string
}

export interface Channel {
  readonly id: string
  readonly name: string
  readonly sectionId: string
  readonly gatewayId?: string
  readonly private: boolean
  readonly topic: string
  readonly coordinatorConversationId?: string
  readonly coordinatorOn?: boolean
  readonly ownBranches?: boolean
  readonly folder?: string
  readonly defaults?: { readonly model: ModelRef; readonly access: AccessMode }
  readonly access?: AccessMode
  readonly notes?: string
  readonly place?: ChannelPlace
  readonly places?: ProjectPlaces
  readonly twinOf?: {
    readonly gateway: string
    readonly channel: string
    readonly chat?: string
  }
  readonly chatFolders?: readonly string[]
  readonly owner?: ChannelOwner
  readonly agents?: readonly AgentStart[]
}

export interface AgentStart {
  readonly agent: string
  readonly model: ModelRef
}

export interface ChannelOwner {
  readonly kind: "person" | "group"
  readonly id: string
}

export interface ChannelPlace {
  readonly revision: number
  readonly homeBox: string | null
  readonly twins: readonly { readonly box: string; readonly channel: string }[]
}

export interface ProjectPlaces {
  readonly home: string
  readonly on: Readonly<Record<string, string>>
  readonly folders?: Readonly<Record<string, string>>
}

export type SessionStatus = "running" | "needs-you" | "idle"

export interface ModelRef {
  readonly provider: string
  readonly modelId: string
}

export interface OwnerAskChoice {
  readonly label: string
  readonly consequence: string
  readonly undo?: "easy" | "costly" | "no"
  readonly effort?: "small" | "medium" | "large"
  readonly pros?: readonly string[]
  readonly cons?: readonly string[]
  readonly detail?: string
  readonly picks?: "folder"
}

export type OwnerAskAssumption =
  | { readonly text: string; readonly basis: "guess" | "fact" }
  | {
      readonly text: string
      readonly basis: "rule"
      readonly rule: { readonly id: string; readonly rev: number }
    }

export interface OwnerAsk {
  readonly askId: string
  readonly question: string
  readonly choices: readonly OwnerAskChoice[]
  readonly recommended: number
  readonly reason: string
  readonly summary?: string
  readonly autoPick?: "allowed" | "never"
  readonly background?: string
  readonly steps?: readonly string[]
  readonly assumptions?: readonly OwnerAskAssumption[]
  readonly kind?: "rule"
  readonly shownAtMs?: number
  readonly screeningDeadlineMs?: number
  readonly stakes?: "low" | "medium" | "high"
  readonly whyYou?: string
  readonly access?: {
    readonly mode: "auto" | "full"
    readonly grants: readonly string[]
  }
}

export interface SessionSummary {
  readonly id: string
  readonly access?: Viewer | "ended"
  readonly ownerName?: string
  readonly away?: string
  readonly channelId: string
  readonly sideOf?: string
  readonly gatewayId?: string
  readonly title: string
  readonly model: ModelRef
  readonly status: SessionStatus
  readonly statusWithoutAsk?: SessionStatus
  readonly startedAt: number
  readonly updatedAt: number
  readonly preview: string
  readonly now?: string
  readonly pinned: boolean
  readonly unread: boolean
  readonly ask?: OwnerAsk
  readonly questions?: readonly TranscriptQuestion[]
  readonly runningSince?: number
  readonly runningSinceOnGateway?: number
  readonly running?: true
  readonly plan?: PlanProgress
  readonly revision: number
}

export interface PlanProgress {
  readonly completed: number
  readonly inProgress: number
  readonly total: number
}

export interface WorkspaceIndex {
  readonly sections: readonly Section[]
  readonly channels: readonly Channel[]
  readonly sessions: readonly SessionSummary[]
  readonly chatPlaces?: readonly ChatPlace[]
}

export interface IndexContradictions {
  readonly sections: readonly string[]
  readonly channels: readonly string[]
  readonly sessions: readonly string[]
}

export function consistentIndex(index: WorkspaceIndex): {
  readonly index: WorkspaceIndex
  readonly contradictions: IndexContradictions
} {
  const firsts = <T extends { readonly id: string }>(
    items: readonly T[],
    belongs: (item: T) => boolean,
  ) => {
    const kept = new Map<string, T>()
    const left: string[] = []
    for (const item of items)
      if (!kept.has(item.id) && belongs(item)) kept.set(item.id, item)
      else left.push(item.id)
    return { kept, left }
  }
  const sections = firsts(index.sections, () => true)
  const channels = firsts(index.channels, (channel) =>
    sections.kept.has(channel.sectionId),
  )
  const sessions = firsts(index.sessions, (session) =>
    channels.kept.has(session.channelId),
  )
  return {
    index: {
      sections: [...sections.kept.values()],
      channels: [...channels.kept.values()],
      sessions: [...sessions.kept.values()],
      chatPlaces: index.chatPlaces,
    },
    contradictions: {
      sections: sections.left,
      channels: channels.left,
      sessions: sessions.left,
    },
  }
}

export const contradicts = (contradictions: IndexContradictions): boolean =>
  contradictions.sections.length > 0 ||
  contradictions.channels.length > 0 ||
  contradictions.sessions.length > 0

export function sameModel(a: ModelRef, b: ModelRef): boolean {
  return a.provider === b.provider && a.modelId === b.modelId
}

export function agentOf(model: ModelRef): AgentId {
  return agentForProvider(model.provider) ?? agentChoices()[0]?.id ?? model.provider
}

export function agentName(agent: AgentId): string {
  return agentChoice(agent)?.name ?? agent
}

export function modelName(model: ModelRef, models: readonly ComposerModel[]): string {
  return listedModel(models, model.provider, model.modelId)?.displayName ?? model.modelId
}

export function nowLine(session: SessionSummary): string | null {
  return session.now !== undefined && session.now.trim() !== "" ? session.now : null
}

export function byRecency(a: SessionSummary, b: SessionSummary): number {
  return b.updatedAt - a.updatedAt
}

export function defaultModel(models: readonly ComposerModel[]): ModelRef | undefined {
  const model = defaultComposerModel(models)
  if (!model) return undefined
  if (defaultRef?.provider !== model.provider || defaultRef.modelId !== model.modelId)
    defaultRef = Object.freeze({ provider: model.provider, modelId: model.modelId })
  return defaultRef
}

let defaultRef: ModelRef | undefined
