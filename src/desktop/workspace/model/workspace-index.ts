import type { Viewer } from "./viewer"

/**
 * How work is organised: sections hold channels, and channels hold sessions,
 * each a conversation with one agent on one model. These are what the
 * workspace shows; the source that supplies them owns them.
 */
import {
  agentChoice,
  agentChoices,
  type AgentId,
} from "../../../onboarding/model/onboarding"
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
  /** Owning gateway ID when populated by a multi-gateway registry. */
  readonly gatewayId?: string
}

export interface Channel {
  readonly id: string
  readonly name: string
  readonly sectionId: string
  /** Owning gateway ID when populated by a multi-gateway registry. */
  readonly gatewayId?: string
  /** Only its members see it; drawn with a lock. */
  readonly private: boolean
  readonly topic: string
  /**
   * The channel’s current main chat, replaced after confirmed erasure.
   * Kept while its coordinator is off, so the channel can leave it out of
   * what it opens at and still say where it runs.
   */
  readonly coordinatorConversationId?: string
  /**
   * Whether its coordinator is on, where it can be switched (a made
   * channel). Off keeps its chat and threads; on again opens the same chat.
   */
  readonly coordinatorOn?: boolean
  /** The local folder its agents work in, where the source says. */
  readonly folder?: string
  /**
   * What a new session in it starts with, where the channel says; absent,
   * a new session starts on the window's default model and access.
   */
  readonly defaults?: { readonly model: ModelRef; readonly access: AccessMode }
  /**
   * The access a new session in it starts at, where the source says, whether
   * or not the catalogue lists its model (`defaults` needs both).
   */
  readonly access?: AccessMode
  /**
   * The person's notes, told to every agent in it. Fixed once the channel is
   * made, so its twin on a box is made with the same words.
   */
  readonly notes?: string
  /**
   * Where its new sessions start, as its own gateway keeps it: the box it
   * starts on (none: its own gateway) and the channel it has on each box.
   * Only a channel on the Mac's gateway is switched
   * (docs/state/services/desktop/workspace/project-place.md).
   */
  readonly place?: ChannelPlace
  /**
   * The project's channels by gateway, once the window has matched its twins
   * on boxes to it: `home` is the one new sessions start in.
   */
  readonly places?: ProjectPlaces
  /**
   * The root this channel on a box is the twin of: the root gateway's own
   * identity and the root's index id there. The window lists its sessions
   * under that root and does not list it.
   */
  readonly twinOf?: { readonly gateway: string; readonly channel: string }
  /** Who owns it, as its gateway says: a person or a team (group). */
  readonly owner?: ChannelOwner
  /**
   * The agents its gateway runs, in the gateway's order, each on the model a
   * new session on it starts on, where the source says. Absent, the window's
   * catalogue says which agents there are.
   */
  readonly agents?: readonly AgentStart[]
}

/** An agent a gateway runs, on the model the catalogue lists that a new session on it starts on. */
export interface AgentStart {
  readonly agent: string
  readonly model: ModelRef
}

/** A person (their principal id) or a team (its group id), as the gateway names them. */
export interface ChannelOwner {
  readonly kind: "person" | "group"
  readonly id: string
}

export interface ChannelPlace {
  readonly version: number
  readonly homeBox: string | null
  /** Each box's twin, by the twin's index id on that box's gateway (unqualified). */
  readonly twins: readonly { readonly box: string; readonly channel: string }[]
}

export interface ProjectPlaces {
  /** The index id of the channel new sessions start in. */
  readonly home: string
  /** Its channel's index id on each gateway it has one on. */
  readonly on: Readonly<Record<string, string>>
}

/**
 * Where a session stands: an agent working, a question or approval waiting
 * on the person, or nothing happening.
 */
export type SessionStatus = "running" | "needs-you" | "idle"

/** A model in the SDK's catalogue, as the composer names it. */
export interface ModelRef {
  readonly provider: string
  readonly modelId: string
}

/** One choice an {@link OwnerAsk} offers, and what happens if it is picked. */
export interface OwnerAskChoice {
  readonly label: string
  readonly consequence: string
  /** How hard it is to take back, when the agent said. */
  readonly undo?: "easy" | "costly" | "no"
  /** How much work it is, when the agent said. */
  readonly effort?: "small" | "medium" | "large"
  /** Up to two lines for it, and against it. */
  readonly pros?: readonly string[]
  readonly cons?: readonly string[]
  readonly detail?: string
}

export type OwnerAskAssumption =
  | { readonly text: string; readonly basis: "guess" | "fact" }
  | {
      readonly text: string
      readonly basis: "rule"
      readonly rule: { readonly id: string; readonly rev: number }
    }

/**
 * A decision an agent asked the person: a short question, two to four
 * choices, and the one the agent recommends with why. Answered by the
 * person's next message in the session, a choice's label or anything else.
 */
export interface OwnerAsk {
  /** New for every ask: a later ask in the same session is a new one. */
  readonly askId: string
  readonly question: string
  readonly choices: readonly OwnerAskChoice[]
  /** Index into `choices` of the one the agent recommends. */
  readonly recommended: number
  readonly reason: string
  /** One line under the question with what it is about. */
  readonly summary?: string
  /** Whether the agent let the recommended choice be picked for the person. */
  readonly autoPick?: "allowed" | "never"
  readonly background?: string
  /** What the agent did to get to the question, one line each. */
  readonly steps?: readonly string[]
  readonly assumptions?: readonly OwnerAskAssumption[]
  readonly kind?: "rule"
  /**
   * Set when the agent asked to raise the session's access: the red card,
   * whose first choice is Approve and whose words are Nessa's.
   */
  readonly access?: {
    readonly mode: "auto" | "full"
    readonly grants: readonly string[]
  }
}

export interface SessionSummary {
  readonly id: string
  /**
   * Set only on a chat someone shared with the person: what the share gives
   * them (`model/viewer.ts`), or that it ended. Absent on the person's own.
   */
  readonly access?: Viewer | "ended"
  readonly ownerName?: string
  /**
   * Set only on a chat shared from another person's own gateway that is
   * away now: that gateway's name. Its view is what was last read.
   */
  readonly away?: string
  readonly channelId: string
  /** Owning gateway ID when populated by a multi-gateway registry. */
  readonly gatewayId?: string
  readonly title: string
  /** The model the session runs on; its provider decides the agent. */
  readonly model: ModelRef
  readonly status: SessionStatus
  /** When it began, in epoch milliseconds. */
  readonly startedAt: number
  /** When anything last happened in it; lists sort by it. */
  readonly updatedAt: number
  /** The last thing said, as the session list previews it. */
  readonly preview: string
  /**
   * What is going on in it now, in one line of the source's own words —
   * "Running the reconnect tests after adding a token bucket" — as the
   * source summarises its turn; absent when the source has nothing to say,
   * and then nothing is shown — nor for a line of only whitespace, which
   * says nothing either (`nowLine`, the one rule). The window never writes
   * one: it is the source's, replaced with the summary it arrives in, at its
   * revision, and kept as it was sent.
   */
  readonly now?: string
  readonly pinned: boolean
  readonly unread: boolean
  /**
   * The decision an agent in it asked the person (`ask_owner`), while they
   * have not written in it since: the session waits on them.
   */
  readonly ask?: OwnerAsk
  /**
   * The questions its agent asked with its own question tool and waits on,
   * oldest first. The row lists each by key; all it asks is read from the
   * live agent (`conversation.questionReview`), and until then it is
   * `loading` and offers no answer. Present only while some wait.
   */
  readonly questions?: readonly TranscriptQuestion[]
  /**
   * When its running turn started, on this window's clock: present exactly
   * while `status` says it runs and the source knows the start.
   */
  readonly runningSince?: number
  readonly running?: true
  /** How far its agent is through the plan it published for its newest turn. */
  readonly plan?: PlanProgress
  /** The source's count of changes to this summary; see `revision.ts`. */
  readonly revision: number
}

/** Step counts of an agent's own plan; never the steps' text. */
export interface PlanProgress {
  readonly completed: number
  readonly inProgress: number
  readonly total: number
}

export interface WorkspaceIndex {
  readonly sections: readonly Section[]
  readonly channels: readonly Channel[]
  readonly sessions: readonly SessionSummary[]
}

/** What an index said that contradicts the rest of it, by id: left out. */
export interface IndexContradictions {
  readonly sections: readonly string[]
  readonly channels: readonly string[]
  readonly sessions: readonly string[]
}

/**
 * The index as the workspace takes it: one section, channel or session per
 * id — the first listed — each channel under a section the index lists, and
 * each session in a channel it keeps. The index comes from outside the
 * window, and a channel under no section, or a session in no channel, would
 * be held but reachable from nowhere the window shows; an id listed twice
 * would have two owners. What is left out is said (`contradictions`), never
 * guessed at.
 */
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
    },
    contradictions: {
      sections: sections.left,
      channels: channels.left,
      sessions: sessions.left,
    },
  }
}

/** Whether an index contradicts itself anywhere. */
export const contradicts = (contradictions: IndexContradictions): boolean =>
  contradictions.sections.length > 0 ||
  contradictions.channels.length > 0 ||
  contradictions.sessions.length > 0

/** Whether two refs name one model: the same provider's same id. */
export function sameModel(a: ModelRef, b: ModelRef): boolean {
  return a.provider === b.provider && a.modelId === b.modelId
}

/** The agent that runs a model, by its provider; the first described agent for a provider nessa runs no agent for. */
export function agentOf(model: ModelRef): AgentId {
  return agentForProvider(model.provider) ?? agentChoices()[0]?.id ?? model.provider
}

/** The agent's name as people say it. */
export function agentName(agent: AgentId): string {
  return agentChoice(agent)?.name ?? agent
}

/** The model's name in the catalogue, or its id when the catalogue has no such model. */
export function modelName(model: ModelRef, models: readonly ComposerModel[]): string {
  return listedModel(models, model.provider, model.modelId)?.displayName ?? model.modelId
}

/**
 * The source's line of what is going on in a session, as it sent it, when
 * it says something; `null` when it is absent or only whitespace. The one
 * rule for whether there is a line to show.
 */
export function nowLine(session: SessionSummary): string | null {
  return session.now !== undefined && session.now.trim() !== "" ? session.now : null
}

/** Newest first. */
export function byRecency(a: SessionSummary, b: SessionSummary): number {
  return b.updatedAt - a.updatedAt
}

/**
 * The model a new session starts on: the composer's default
 * (`defaultComposerModel`, the one owner of that choice), or nothing when
 * the catalogue has no model at all — then no new session starts.
 */
export function defaultModel(models: readonly ComposerModel[]): ModelRef | undefined {
  const model = defaultComposerModel(models)
  if (!model) return undefined
  if (defaultRef?.provider !== model.provider || defaultRef.modelId !== model.modelId)
    defaultRef = Object.freeze({ provider: model.provider, modelId: model.modelId })
  return defaultRef
}

let defaultRef: ModelRef | undefined
