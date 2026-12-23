/**
 * The gateway's conversations read as the workspace's own types: a list row
 * as a session's summary, a conversation view as its transcript, a pending
 * permission as its approval. Pure — no client, no clock: what the adapter
 * (`gateway-source.ts`) knows besides the wire is passed in, and the
 * revisions it mints are its own. A turn the gateway says failed, was
 * cancelled, or was left unresolved keeps that status and the diagnostic it
 * sent, including a typed authentication refusal. The pane omits that
 * refusal's mark only while the sign-in card is showing. A local retry that
 * hides the card therefore still has the mark. `requiredWorkFailed` stays on
 * the message that carries the mark, so the pane keeps an independent
 * required-work failure beside the card. Questions
 * the view lists, and a notice that a review or question was left out, are
 * kept; a question or notice that names nothing is left out.
 *
 * The gateway has no sections, so the index has one, and every channel the
 * gateway lists is in it: its default channel as `gatewayChannel`, then the
 * person's own (`channelFrom`). It keeps no pin and no unread mark, so every
 * summary is unpinned and read. Its summaries name no model: the one passed
 * in is the adapter's best word for it (`modelFor`).
 */
import {
  clientDueAtMs,
  type AgentsListResult,
  type ConversationAgentSource,
  type ConversationMessageApp,
  type ImageAttachment,
  type LinkedFile,
  type ConversationPermission,
  type ConversationReviewEntry,
  type ConversationQuestionEntry,
  type QuestionDetail,
  type ReviewDetail,
  type ConversationSummary,
  type ConversationTool,
  type ConversationView,
  type Channel as WireChannel,
  type OwnerAsk as WireOwnerAsk,
} from "@nessa/client/internal"
import {
  referencedContent,
  type AgentSource,
  type UploadedFileReference,
  historyExtent,
  placeNotes,
  placePublished,
  shownNote,
  usageLimitOnClientClock,
} from "../../../../conversation"
import { isPlanCall } from "../../model/agent-plan"
import { nudgeNames } from "../../model/named-file-nudge"
import { defaultAccess } from "../../model/access"
import { DEFAULT_CHANNEL_ID } from "../../model/gateway-id"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import {
  answeringTurns,
  retryCaption,
  saidUnderMessage,
  retryChains,
  showsTerminal,
} from "../../model/retry"
import { encodeId } from "../../../model/id-encoding"
import type {
  Approval,
  ApprovalChoice,
  ApprovalOption,
  ApprovalOrigin,
  Handoff,
  Message,
  MessageApp,
  FilePart,
  Part,
  Transcript,
  TranscriptQuestion,
  TranscriptUnread,
  TurnMessage,
  TurnTerminal,
} from "../../model/transcript"
import { isScreeningAsk } from "../../model/waiting-decisions"
import type { BrowserAsk } from "../../model/browser-ask"
import type { PublishAsk } from "../../model/publish-ask"
import {
  type AgentStart,
  type Channel,
  type ModelRef,
  type OwnerAsk,
  type Section,
  type SessionSummary,
} from "../../model/workspace-index"
import {
  runningSetup,
  setupStepLabel,
  type MachineSetup,
} from "../../model/machine-setup"
import type { ModelControl } from "../../model/model-choice"
import { askedReason, toolStep } from "./gateway-steps"
import { gatewayToolWidget } from "./tool-widget"

const emptyModelControl: ModelControl = Object.freeze({})
const nextTurnModelControl: ModelControl = Object.freeze({ effect: "nextTurn" })
const subsequentResponsesModelControl: ModelControl = Object.freeze({
  effect: "subsequentResponses",
})
const emptyApprovals: readonly Approval[] = Object.freeze([])
const emptyFiles: readonly FilePart[] = Object.freeze([])
const emptyQuestions: readonly TranscriptQuestion[] = Object.freeze([])

function modelControlFrom(view: ConversationView): ModelControl {
  if (view.modelChange) {
    return {
      pending: { ...view.modelChange },
      ...(view.modelChangeEffect ? { effect: view.modelChangeEffect } : {}),
    }
  }
  switch (view.modelChangeEffect) {
    case "nextTurn":
      return nextTurnModelControl
    case "subsequentResponses":
      return subsequentResponsesModelControl
    case undefined:
      return emptyModelControl
  }
}

/** The one section the gateway's conversations are listed under. */
export const gatewaySection: Section = { id: "gateway", name: "Nessa" }

/** The gateway's default channel: every conversation made in no other. */
export const gatewayChannel: Channel = {
  id: DEFAULT_CHANNEL_ID,
  name: "Conversations",
  sectionId: gatewaySection.id,
  private: false,
  topic: "",
}

/** The gateway's id for its default channel, which the index names `gatewayChannel`. */
const defaultChannelId = "default"

/** A channel's id in the index, from the gateway's: its default one is `gatewayChannel`. */
export function channelIdFrom(gatewayId: string | undefined): string {
  return gatewayId === undefined || gatewayId === defaultChannelId
    ? gatewayChannel.id
    : gatewayId
}

/** The gateway's id for a channel the index names, for `conversation.create`; none for its default. */
export function gatewayChannelId(channelId: string): string | undefined {
  return channelId === gatewayChannel.id ? undefined : channelId
}

/** The gateway's id for a channel the index names, its default one included: what a method that always names a channel takes. */
export function gatewayChannelRef(channelId: string): string {
  return gatewayChannelId(channelId) ?? defaultChannelId
}

function catalogueModel(
  catalog: AgentsListResult | undefined,
  agent: string,
  modelId: string,
): ModelRef | undefined {
  const provider = agentChoice(agent)?.description.catalogProvider
  const listed = catalog?.agents
    .find((option) => option.agent === agent)
    ?.models.some((model) => model.modelId === modelId)
  return provider !== undefined && listed ? { provider, modelId } : undefined
}

export function agentStartsOn(
  catalog: AgentsListResult | undefined,
  agent: string,
  modelId: string,
): ModelRef | undefined {
  const entry = catalog?.agents.find((option) => option.agent === agent)
  return [modelId, ...(entry?.models.map((option) => option.modelId) ?? [])]
    .map((id) => catalogueModel(catalog, agent, id))
    .find((model) => model !== undefined)
}

function starts(catalog: AgentsListResult): string {
  return JSON.stringify([
    catalog.defaultAgent,
    catalog.agents.map((option) => [
      option.agent,
      option.defaultModel,
      option.models.map((model) => model.modelId),
    ]),
  ])
}

export function sameStarts(a: AgentsListResult, b: AgentsListResult): boolean {
  return starts(a) === starts(b)
}

/** The model a new conversation in the gateway's default channel starts on: its default agent's (`agentStartsOn`). */
export function gatewayDefaultModel(catalog: AgentsListResult): ModelRef | undefined {
  const agent = catalog.agents.find((entry) => entry.agent === catalog.defaultAgent)
  return agent && agentStartsOn(catalog, agent.agent, agent.defaultModel)
}

export function agentStarts(catalog: AgentsListResult): AgentStart[] {
  return catalog.agents.flatMap((option) => {
    const model = agentStartsOn(catalog, option.agent, option.defaultModel)
    return model ? [{ agent: option.agent, model }] : []
  })
}

/** `channel` with the agents its gateway runs, as `catalog` says. */
export function runningAgents(channel: Channel, catalog: AgentsListResult): Channel {
  return { ...channel, agents: agentStarts(catalog) }
}

/** The gateway's default channel starting on `startsOn`, or on nothing of its own when it is unknown. */
export function startingOn(channel: Channel, startsOn: ModelRef | undefined): Channel {
  const { defaults: _held, ...rest } = channel
  return startsOn
    ? { ...rest, defaults: { model: startsOn, access: channel.access ?? defaultAccess } }
    : rest
}

export function channelFrom(wire: WireChannel, catalog?: AgentsListResult): Channel {
  const coordinator = {
    ...(wire.coordinatorConversationId
      ? { coordinatorConversationId: wire.coordinatorConversationId }
      : {}),
    coordinatorOn: wire.coordinatorOn,
  }
  // A gateway that keeps no channels names no coordinator for its default
  // one, and there is no switch to show.
  const place = {
    place: {
      ...wire.place,
      twins: wire.place.twins.map((twin) => ({
        ...twin,
        channel: channelIdFrom(twin.channel),
      })),
    },
    ...(wire.twinOf
      ? {
          twinOf: {
            gateway: wire.twinOf.gateway,
            channel: channelIdFrom(wire.twinOf.channel),
          },
        }
      : {}),
  }
  const runs = { agents: catalog ? agentStarts(catalog) : [] }
  if (wire.channelId === defaultChannelId)
    return startingOn(
      {
        ...gatewayChannel,
        owner: wire.owner,
        folder: wire.folder,
        access: wire.approvalMode,
        ...(wire.coordinatorConversationId ? coordinator : {}),
        ...place,
        ...runs,
      },
      catalog && gatewayDefaultModel(catalog),
    )
  const model =
    wire.agent && wire.model
      ? catalog
        ? agentStartsOn(catalog, wire.agent, wire.model)
        : describedModel(wire.agent, wire.model)
      : undefined
  return {
    id: wire.channelId,
    name: wire.name,
    sectionId: gatewaySection.id,
    private: false,
    topic: "",
    owner: wire.owner,
    folder: wire.folder,
    ...coordinator,
    access: wire.approvalMode,
    ...(model ? { defaults: { model, access: wire.approvalMode } } : {}),
    ...(wire.notes === "" ? {} : { notes: wire.notes }),
    ...place,
    ...runs,
  }
}

/** What the adapter knows of a session besides its list row. */
export interface SummaryContext {
  readonly model: ModelRef
  /** The last conversation read of it asks the person something. */
  readonly waitingOnPerson: boolean
  /** A gateway time moved onto this window's clock, by the newest list frame's offset. */
  readonly onWindowClock: (gatewayMs: number) => number
  /** All each question the row lists asks, as read so far (`questionDetails`). */
  readonly questionDetails?: readonly QuestionDetail[]
}

/** A list row as the session's summary, without the revision the adapter mints for it. */
export function summaryFrom(
  row: ConversationSummary,
  context: SummaryContext,
): Omit<SessionSummary, "revision"> {
  return {
    id: row.conversationId,
    channelId: channelIdFrom(row.channelId),
    title: row.title ?? "",
    model: context.model,
    // An ask waits on the person whether or not the window follows it: the
    // row says so, unlike a review, which only a followed view shows.
    status:
      context.waitingOnPerson ||
      (row.ask && !isScreeningAsk(row.ask)) ||
      row.questions?.length
        ? "needs-you"
        : row.running
          ? "running"
          : "idle",
    startedAt: row.createdAtMs,
    updatedAt: row.updatedAtMs,
    preview: row.preview ?? "",
    pinned: false,
    unread: false,
    ...(row.ask
      ? {
          ask: askFrom(row.ask),
        }
      : {}),
    ...(row.questions?.length
      ? { questions: questionsFrom(row.questions, context.questionDetails ?? []) }
      : {}),
    ...(row.running ? { running: true as const } : {}),
    ...(row.running && row.runningSinceMs !== undefined
      ? { runningSince: context.onWindowClock(row.runningSinceMs) }
      : {}),
    ...(row.plan ? { plan: { ...row.plan } } : {}),
  }
}

/**
 * An agent's ask in the workspace's words: what the client checked, with each
 * optional part only when the agent gave it. A list row and a decision read it
 * the same way.
 */
export function askFrom(ask: WireOwnerAsk): OwnerAsk {
  return {
    askId: ask.askId,
    question: ask.question,
    choices: ask.choices.map(
      ({ label, consequence, undo, effort, pros, cons, detail }) => ({
        label,
        consequence,
        ...(undo === undefined ? {} : { undo }),
        ...(effort === undefined ? {} : { effort }),
        ...(pros?.length ? { pros } : {}),
        ...(cons?.length ? { cons } : {}),
        ...(detail === undefined ? {} : { detail }),
      }),
    ),
    recommended: ask.recommended,
    reason: ask.reason,
    ...(ask.summary === undefined ? {} : { summary: ask.summary }),
    ...(ask.autoPick === undefined ? {} : { autoPick: ask.autoPick }),
    ...(ask.background === undefined ? {} : { background: ask.background }),
    ...(ask.steps?.length ? { steps: [...ask.steps] } : {}),
    ...(ask.assumptions?.length
      ? {
          assumptions: ask.assumptions.map((each) =>
            each.basis === "rule" && each.rule !== undefined
              ? {
                  text: each.text,
                  basis: "rule" as const,
                  rule: { id: each.rule.id, rev: each.rule.rev },
                }
              : {
                  text: each.text,
                  basis: each.basis === "fact" ? ("fact" as const) : ("guess" as const),
                },
          ),
        }
      : {}),
    ...(ask.access
      ? { access: { mode: ask.access.mode, grants: [...ask.access.grants] } }
      : {}),
    ...(ask.kind === undefined ? {} : { kind: ask.kind }),
    ...(ask.shownAtMs === undefined ? {} : { shownAtMs: ask.shownAtMs }),
    ...(ask.screeningDeadlineMs === undefined
      ? {}
      : { screeningDeadlineMs: ask.screeningDeadlineMs }),
    ...(ask.stakes === undefined ? {} : { stakes: ask.stakes }),
    ...(ask.whyYou === undefined ? {} : { whyYou: ask.whyYou }),
  }
}

type Said = Omit<SessionSummary, "revision">

/**
 * How each field of a summary is compared: a total table, so a field added to
 * `SessionSummary` does not compile until it says how it is compared.
 */
const sameField: {
  readonly [K in keyof Required<Said>]: (a: Said[K], b: Said[K]) => boolean
} = {
  id: Object.is,
  access: Object.is,
  ownerName: Object.is,
  away: Object.is,
  channelId: Object.is,
  gatewayId: Object.is,
  title: Object.is,
  model: (a, b) => a.provider === b.provider && a.modelId === b.modelId,
  status: Object.is,
  startedAt: Object.is,
  updatedAt: Object.is,
  preview: Object.is,
  now: Object.is,
  pinned: Object.is,
  unread: Object.is,
  ask: (a, b) =>
    a?.askId === b?.askId &&
    a?.shownAtMs === b?.shownAtMs &&
    a?.screeningDeadlineMs === b?.screeningDeadlineMs &&
    a?.stakes === b?.stakes &&
    a?.whyYou === b?.whyYou,
  // A question is never changed in place either: a new one has a new key,
  // and it changes only as all it asks is read.
  questions: (a, b) =>
    (a?.length ?? 0) === (b?.length ?? 0) &&
    (a ?? []).every((each, index) => {
      const other = b?.[index]
      return (
        each.key === other?.key &&
        each.loading === other?.loading &&
        each.questionId === other?.questionId
      )
    }),
  runningSince: Object.is,
  running: Object.is,
  plan: (a, b) =>
    a?.completed === b?.completed &&
    a?.inProgress === b?.inProgress &&
    a?.total === b?.total,
}

/** Whether two summaries say the same, revisions aside. */
export function sameSummary(a: Said, b: Said): boolean {
  return (Object.keys(sameField) as (keyof Said)[]).every((key) =>
    (sameField[key] as (x: unknown, y: unknown) => boolean)(a[key], b[key]),
  )
}

export function runningModel(
  view: ConversationView | undefined,
  catalog: AgentsListResult | undefined,
): ModelRef | undefined {
  const running = view?.model
  if (running === undefined) return undefined
  const agent = view?.runtime?.agent
  const runs = catalog?.agents.find(
    (option) =>
      (agent === undefined || option.agent === agent) &&
      option.models.some((model) => model.modelId === running),
  )
  return runs && catalogueModel(catalog, runs.agent, running)
}

function describedModel(agent: string, modelId: string): ModelRef | undefined {
  const provider = agentChoice(agent)?.description.catalogProvider
  return provider === undefined ? undefined : { provider, modelId }
}

export function heldModel(view: ConversationView | undefined): ModelRef | undefined {
  const modelId = view?.model
  const agent = view?.runtime?.agent
  return modelId === undefined || agent === undefined
    ? undefined
    : describedModel(agent, modelId)
}

export function modelFor(
  known: ModelRef | undefined,
  gatewayDefault: ModelRef | undefined,
): ModelRef {
  return known ?? gatewayDefault ?? { provider: "", modelId: "" }
}

/**
 * An approval's id: the review's key as the view lists it, new for every
 * review opened, so a review whose ids are used again is a new approval.
 */
export function approvalId(entry: ConversationReviewEntry): string {
  return entry.review
}

/**
 * Who asked for a review, as the workspace says it: the agent, or an MCP App
 * naming the tool it asked to call. A total table, so a kind the protocol
 * adds does not compile until it says who that is. The client refuses a view
 * with an app's review that names no server or tool (`conversation-validate.ts`;
 * its test "reads who asked for a review"), so the empty text below stands in
 * for nothing a read can hold.
 */
/**
 * What a view's option decides, as the card's choice. A total table: an
 * effect the protocol adds does not compile until it says which choice it is.
 * The view has no effect that reaches past this request.
 */
const approvalChoices: {
  readonly [K in ConversationPermission["options"][number]["effect"]]: ApprovalChoice
} = {
  allow: "once",
  deny: "deny",
}

export function remembersAllow(
  option: ConversationPermission["options"][number],
): boolean {
  return option.effect === "allow" && option.remembers
}

/** The answers a review offers, in the order the view lists them. */
function approvalOptions(permission: ConversationPermission): readonly ApprovalOption[] {
  return permission.options.map((option) => ({
    id: option.id,
    label: option.label,
    choice: remembersAllow(option) ? "always" : approvalChoices[option.effect],
  }))
}

const approvalOrigins: {
  readonly [K in ConversationPermission["origin"]["kind"]]: (
    origin: ConversationPermission["origin"],
  ) => ApprovalOrigin
} = {
  harness: () => ({ kind: "agent" }),
  app: (origin) => ({
    kind: "app",
    server: origin.server ?? "",
    tool: origin.tool ?? "",
  }),
}

function browserAsk(asked: NonNullable<ConversationPermission["browser"]>): BrowserAsk {
  return {
    tool: asked.tool,
    ...(asked.site ? { site: asked.site } : {}),
    sites: asked.sites ?? [],
    ...(asked.tab ? { tab: asked.tab } : {}),
    ...(asked.document ? { document: asked.document } : {}),
    ...(asked.request ? { request: asked.request } : {}),
    ...(asked.url ? { url: asked.url } : {}),
    steps: (asked.steps ?? []).map((step) => ({
      kind: step.kind,
      ...(step.element !== undefined ? { element: step.element } : {}),
      ...(step.text !== undefined ? { text: step.text } : {}),
      ...(step.omitted !== undefined ? { omitted: step.omitted } : {}),
      ...(step.key !== undefined ? { key: step.key } : {}),
      ...(step.deltaY !== undefined ? { deltaY: step.deltaY } : {}),
    })),
    tabs: (asked.tabs ?? []).map((tab) => ({ title: tab.title, site: tab.site })),
    ...(asked.tabsOmitted ? { tabsOmitted: asked.tabsOmitted } : {}),
  }
}

function publishAsk(asked: NonNullable<ConversationPermission["publish"]>): PublishAsk {
  const { artifactId, version, title, kind, access, together, takenDown } = asked
  const { pageId, url, note } = asked
  return {
    artifactId,
    version,
    title,
    kind,
    access,
    together,
    takenDown,
    ...(pageId === undefined ? {} : { pageId }),
    ...(url === undefined ? {} : { url }),
    ...(note === undefined ? {} : { note }),
  }
}

/** The review key an approval id names, or `null` for an id this adapter did not write. */
export function reviewOf(id: string): string | null {
  return /^[0-9a-f]{32}$/.test(id) ? id : null
}

/**
 * A message's id. A turn's input is under its execution id, encoded — the
 * window's own message ids are UUIDs, which encode as themselves, so the
 * message it sent is found under the id it sent it with — and the agent's
 * reply under its execution id and `/reply`: an encoded id has no `/`, so
 * no reply's id is any input's.
 */
export const inputId = (executionId: string) => encodeId(executionId)
export const replyId = (executionId: string) => `${executionId}/reply`
/**
 * The messages holding files the agent published outside any turn the view
 * shows (`placePublished`): those of turns it left out, before the first turn,
 * and those published while no turn ran, after the last. Each begins with `/`,
 * which neither an input's id (encoded: no `/`) nor a reply's (an execution
 * id, then `/reply`) can.
 */
export const publishedBeforeId = "/published/before"
export const publishedAfterId = "/published"
/**
 * The message a note somebody left is shown as, under the note's own name,
 * encoded: `/note:` and no other `/`, which no input's id (no `/`), reply's
 * (ending `/reply`) or published files' (`/published…`) can be.
 */
export const noteId = (messageId: string) => `/note:${encodeId(messageId)}`
/**
 * The line for a record this read could not apply, under that record's
 * position. `/unreadable:` and no other `/`, which no input, reply, note or
 * published-files id can be.
 */
export const unreadableId = (id: string) => `/unreadable:${encodeId(id)}`

/**
 * The line where the agent ran on in a new session, under the handoff's own
 * name: `/handoff:` and no other `/`. A fork's copied turns are under its
 * name and their place in the copy, `/handoff:<name>/<n>` for what was said
 * and `/handoff:<name>/<n>/reply` for the reply, which no other id can be.
 */
function transcriptHandoff(handoff: ConversationView["handoffs"][number]): Handoff {
  switch (handoff.kind) {
    case "switch":
      if (!handoff.from || !handoff.to) throw new Error("Missing switch endpoints")
      return { kind: "switch", from: handoff.from, to: handoff.to }
    case "restart":
      if (!handoff.to) throw new Error("Missing restart target")
      return { kind: "restart", to: handoff.to }
    case "fork":
      return { kind: "fork", omittedTurns: handoff.omittedTurns ?? 0 }
  }
}

export const handoffId = (id: string) => `/handoff:${encodeId(id)}`
const carriedId = (id: string, index: number, reply: boolean) =>
  `${handoffId(id)}/${index}${reply ? "/reply" : ""}`

/** The final line when the gap list was cut. Not a record position. */
export const unreadableOverflowId = "/unreadable-more"

/** A file the agent published, as the part a message shows it by. */
function publishedPart(artifact: ConversationView["artifacts"][number]): FilePart {
  return {
    kind: "file",
    artifactId: artifact.artifactId,
    version: artifact.version,
    name: artifact.name,
    ...(artifact.title === undefined ? {} : { title: artifact.title }),
    digest: artifact.digest,
    mimeType: artifact.mimeType,
    size: artifact.size,
  }
}

/**
 * The MCP App that wrote a turn of the person's, by its server and tool, as
 * the view names it (#390); nothing for the person's own.
 */
function writtenBy(
  app: ConversationMessageApp | undefined,
  agent: ConversationAgentSource | undefined,
  plugin: string | undefined,
): { app?: MessageApp; agent?: AgentSource; plugin?: string } {
  return {
    ...(app ? { app: { server: app.server, tool: app.tool } } : {}),
    ...(agent ? { agent } : {}),
    ...(plugin === undefined ? {} : { plugin }),
  }
}

function nudgeOf(executionId: string, text: string): { nudge?: readonly string[] } {
  const names = nudgeNames(executionId, text)
  return names ? { nudge: names } : {}
}

/** Input references use the conversation owner's mapping, without reconstructed metadata. */
function inputParts(
  text: string,
  images: readonly ImageAttachment[],
  files: readonly LinkedFile[],
  uploads: readonly UploadedFileReference[] = [],
): Part[] {
  const content = referencedContent("", images, files, uploads).filter(
    (part) =>
      part.type === "image-reference" ||
      part.type === "file-reference" ||
      part.type === "uploaded-file-reference",
  )
  if (!text && content.length === 0) return []
  return [
    { kind: "text", text },
    ...(content.length ? [{ kind: "attachments" as const, content }] : []),
  ]
}

/**
 * A conversation view as the session's transcript, at the revision the
 * adapter minted for it. `seen` answers when the adapter first saw a message
 * — the gateway's view carries no message times — and keeps answering the same.
 *
 * Each turn is the input under its execution id and, once it has output,
 * the agent's reply: its text fragments joined where the provider says they
 * belong together, a Nessa notice as text, each tool call a step and — for a
 * tool that declared an MCP App — the widget part its UI is drawn in
 * (`gatewayToolWidget`). A turn the gateway says failed, was cancelled, or
 * was left unresolved keeps that status and, when the gateway sent one, its
 * diagnostic — on the reply when there is one, otherwise on the input.
 * Authentication recovery stays the latest input's typed refusal, and that
 * turn does not also carry the diagnostic. An earlier refusal keeps the
 * mark the gateway reported. Thoughts are not shown. A question
 * the agent is waiting on is kept as the view listed it. A notice that a
 * review or question was left out of the view is kept in the view's words. A file the agent published
 * ends the reply of the turn that was running when it was published; one
 * published by a turn the bounded view left out is in a message of its own
 * before the first turn, and one published while none ran in one after the
 * last (`placePublished`). Inputs still
 * waiting follow, so a message the window sent is found as soon as the
 * gateway holds it. A note somebody left is a message of its own right after
 * the turn it followed, or the input still waiting it followed; one left
 * before any turn, or after a turn the bounded view left out, is first
 * (`placeNotes`). A record this read could not apply is a line of its own
 * in the same places, and so is a switch to another agent. A fork's copied
 * turns come first of all, as the turns they were, then the line saying
 * they were copied.
 *
 * The view's `truncated` and `transcriptState` are carried as `history`.
 * This surface does not fold committed records to fill in what the view
 * left out (one fold, `docs/design/record-subscriptions.md`).
 */

export function transcriptFrom(
  view: ConversationView & { readonly unread?: TranscriptUnread },
  revision: number,
  seen: (messageId: string) => number,
  /** When the view arrived, on the window's clock: its deadline is put on that clock. */
  receivedAtMs: number,
  /** What each review the view lists shows, as read so far (`reviewDetails`). */
  details: readonly ReviewDetail[] = [],
  /** All each question the view lists asks, as read so far (`questionDetails`). */
  questionDetails: readonly QuestionDetail[] = [],
): Transcript {
  const tools = new Map(
    view.tools.map((tool) => [JSON.stringify([tool.executionId, tool.toolId]), tool]),
  )
  const listed = new Set(view.messages.map((turn) => turn.executionId))
  const plans = view.messages.flatMap((turn) => (turn.plan ? [turn.plan] : []))
  const plannedTurns = new Set(
    view.messages.flatMap((turn) => (turn.plan ? [turn.executionId] : [])),
  )
  const published = placePublished(view.artifacts, listed)
  // The inputs still waiting that the view lists apart from its turns: drawn
  // after every turn, as the panel draws them.
  const unlisted = view.pending.filter((waiting) => !listed.has(waiting.executionId))
  const waitingIds = unlisted.map((waiting) => waiting.executionId)
  // Recovery owns a typed refusal only while that turn is still the latest
  // input. A later turn or a later waiting input leaves the older mark.
  const latestInputId = unlisted.at(-1)?.executionId ?? view.messages.at(-1)?.executionId
  const notes = placeNotes(view.notes, listed, waitingIds)
  const unreadable = placeNotes(view.unreadable, listed, waitingIds)
  // A switch goes where a note would; a fork is how the conversation began.
  const switches = placeNotes(
    view.handoffs.filter((handoff) => handoff.kind !== "fork"),
    listed,
    waitingIds,
  )
  // Getting its machine ready, on the window's clock, as the gateway's
  // deadlines are put on it.
  const setups: MachineSetup[] = (view.setup ?? []).map((setup) => ({
    state: setup.state,
    ...(setup.executionId === undefined ? {} : { executionId: setup.executionId }),
    steps: setup.steps.map((step) => ({
      step: step.step,
      startedAtMs: clientDueAtMs(step.startedAtMs, view.serverNowMs, receivedAtMs),
      ...(step.endedAtMs === undefined
        ? {}
        : { endedAtMs: clientDueAtMs(step.endedAtMs, view.serverNowMs, receivedAtMs) }),
    })),
  }))
  const readyFor = new Map(
    setups.flatMap((setup) =>
      setup.state === "ready" && setup.executionId !== undefined
        ? [[setup.executionId, setup] as const]
        : [],
    ),
  )
  const messages: Message[] = []
  const pushHandoffs = (left: readonly ConversationView["handoffs"][number][]) => {
    for (const handoff of left) {
      const id = handoffId(handoff.handoffId)
      messages.push({
        id,
        role: "handoff",
        at: seen(id),
        parts: [],
        handoff: transcriptHandoff(handoff),
      })
    }
  }
  // A fork's copied turns are drawn as the turns they were, before the line
  // that says they were copied, and before anything the fork said itself.
  for (const fork of view.handoffs.filter((handoff) => handoff.kind === "fork")) {
    ;(fork.turns ?? []).forEach((turn, index) => {
      if (turn.said !== undefined) {
        const id = carriedId(fork.handoffId, index, false)
        messages.push({
          id,
          role: "user",
          at: seen(id),
          parts: [{ kind: "text", text: turn.said }],
          agent: turn.agent,
          plugin: turn.plugin,
        })
      }
      if (turn.reply !== undefined) {
        const id = carriedId(fork.handoffId, index, true)
        messages.push({
          id,
          role: "agent",
          at: seen(id),
          parts: [{ kind: "text", text: turn.reply }],
        })
      }
    })
    pushHandoffs([fork])
  }
  const pushNotes = (left: readonly ConversationView["notes"][number][]) => {
    for (const note of left) {
      const id = noteId(note.messageId)
      messages.push({ id, role: "note", at: seen(id), parts: [], note: shownNote(note) })
    }
  }
  const pushUnreadable = (left: readonly ConversationView["unreadable"][number][]) => {
    for (const part of left) {
      const id = unreadableId(part.id)
      messages.push({
        id,
        role: "unreadable",
        at: seen(id),
        parts: [],
        unreadable: {
          id: part.id,
          ...(part.afterExecutionId === undefined
            ? {}
            : { afterExecutionId: part.afterExecutionId }),
        },
      })
    }
  }
  pushUnreadable(unreadable.before)
  pushNotes(notes.before)
  pushHandoffs(switches.before)
  if (published.before.length > 0)
    messages.push({
      id: publishedBeforeId,
      role: "agent",
      at: seen(publishedBeforeId),
      parts: published.before.map(publishedPart),
    })
  let activity: Transcript["activity"] = null
  // The turns the gateway sent again for the person are one message: the
  // chain's first input, the attempts' parts in order, and one caption over
  // it that says where the retries stand (`model/retry.ts`).
  const chains = retryChains(view.messages)
  for (const chain of chains) {
    const first = chain[0]
    const turn = chain.at(-1)
    if (!first || !turn) continue
    const input = inputId(first.executionId)
    const working = turn.status === "running" || turn.status === "queued"
    const stood = retryCaption(
      chain,
      turn.retryAtMs === undefined
        ? undefined
        : clientDueAtMs(turn.retryAtMs, view.serverNowMs, receivedAtMs),
    )
    const ownCard =
      chain.length === 1 &&
      (turn.authenticationRequired !== undefined || turn.usageLimit !== undefined)
    const nudge = nudgeOf(first.executionId, first.userText)
    const wordsAlone =
      nudge.nudge === undefined &&
      first.app === undefined &&
      first.agent === undefined &&
      first.plugin === undefined &&
      first.userText.trim() !== "" &&
      first.attachments.length === 0 &&
      first.files.length === 0 &&
      (first.uploads ?? []).length === 0
    const retry =
      stood === undefined || !saidUnderMessage(stood)
        ? stood
        : ownCard || turn.budgetExhausted !== undefined
          ? undefined
          : wordsAlone
            ? { ...stood, resend: first.userText }
            : stood
    const answering = first.artifact?.commentId
      ? answeringTurns(chains, chain)
      : undefined
    const user: TurnMessage = {
      id: input,
      role: "user",
      at: seen(input),
      turn: first.turn,
      parts: inputParts(first.userText, first.attachments, first.files, first.uploads),
      ...writtenBy(first.app, first.agent, first.plugin),
      ...nudge,
      ...(retry ? { retry } : {}),
      ...(first.artifact ? { artifact: first.artifact } : {}),
      ...(answering
        ? {
            threadAsk: {
              executions: answering.executions,
              working: !answering.ended,
            },
          }
        : {}),
    }
    const parts: Part[] = []
    let lastTool: ConversationTool | undefined
    let planned: string | undefined
    for (const attempt of chain) {
      if (plannedTurns.has(attempt.executionId)) planned = attempt.executionId
      const attemptWorking = attempt.status === "running" || attempt.status === "queued"
      const attemptStart = parts.length
      for (const part of attempt.parts) {
        if (part.kind === "text" || part.kind === "local_notice") {
          const last = parts.length > attemptStart ? parts[parts.length - 1] : undefined
          if (
            part.kind === "text" &&
            last?.kind === "text" &&
            part.messageId !== undefined &&
            last.messageId === part.messageId
          )
            parts[parts.length - 1] = {
              kind: "text",
              text: last.text + part.text,
              messageId: last.messageId,
            }
          else
            parts.push({
              kind: "text",
              text: part.text,
              ...(part.kind === "text" && part.messageId !== undefined
                ? { messageId: part.messageId }
                : {}),
            })
        } else if (part.kind === "tool") {
          const tool = tools.get(JSON.stringify([attempt.executionId, part.toolId]))
          if (!tool) continue
          if (isPlanCall(tool)) continue
          lastTool = tool
          parts.push(
            toolStep(tool, {
              turnEnded: !attemptWorking,
              serverNowMs: view.serverNowMs,
              receivedAtMs,
            }),
          )
          const widget = gatewayToolWidget(view.conversationId, tool)
          if (widget) parts.push(widget)
        }
      }
      parts.push(
        ...(published.byExecution.get(attempt.executionId) ?? []).map(publishedPart),
      )
    }
    const ended = showsTerminal(chain) ? turnTerminal(turn) : undefined
    const terminal =
      ended && saidUnderMessage(retry) && user.parts.length > 0
        ? { ...ended, onMessage: true as const }
        : ended
    const usageLimit =
      turn.usageLimit === undefined
        ? undefined
        : usageLimitOnClientClock(turn.usageLimit, view.serverNowMs, receivedAtMs)
    const marked =
      terminal || usageLimit
        ? {
            ...(terminal ? { terminal } : {}),
            executionId: turn.executionId,
            ...(turn.requiredWorkFailed === true
              ? { requiredWorkFailed: true as const }
              : {}),
            ...(usageLimit ? { usageLimit } : {}),
          }
        : undefined
    if (parts.length > 0 || planned !== undefined) {
      const reply = replyId(first.executionId)
      const ready = chain
        .map((attempt) => readyFor.get(attempt.executionId))
        .filter((each) => each !== undefined)
        .at(-1)
      const agent: TurnMessage = {
        id: reply,
        role: "agent",
        at: seen(reply),
        turn: first.turn,
        parts,
        ...(ready ? { setup: ready } : {}),
        // The turn's own status says whether its reply is still being written.
        ...(working ? { working: true as const } : {}),
        ...(planned !== undefined ? { plan: planned } : {}),
      }
      if (user.parts.length > 0) messages.push(user)
      messages.push(marked ? { ...agent, ...marked } : agent)
    } else if (user.parts.length > 0)
      messages.push(marked ? { ...user, ...marked } : user)
    else if (marked)
      messages.push({
        id: replyId(first.executionId),
        role: "agent",
        at: seen(input),
        turn: first.turn,
        parts: [],
        ...marked,
      })
    for (const attempt of chain) {
      pushUnreadable(unreadable.byExecution.get(attempt.executionId) ?? [])
      pushNotes(notes.byExecution.get(attempt.executionId) ?? [])
      pushHandoffs(switches.byExecution.get(attempt.executionId) ?? [])
    }
    // A turn at work with nothing streaming yet: what it is doing, and since it was asked.
    if (working && parts[parts.length - 1]?.kind !== "text")
      activity = { label: lastTool?.title || "Thinking", since: seen(input) }
  }
  // While its machine is made ready, that is what it is doing: named step by
  // step, timed from the first, ahead of anything the agent says.
  const setting = runningSetup(setups)
  const step = setting?.steps.at(-1)
  if (setting && step)
    activity = {
      label: setupStepLabel(step.step, view.runtime?.agent),
      since: setting.steps[0]?.startedAtMs ?? step.startedAtMs,
      setup: true,
    }
  if (published.after.length > 0)
    messages.push({
      id: publishedAfterId,
      role: "agent",
      at: seen(publishedAfterId),
      parts: published.after.map(publishedPart),
    })
  for (const waiting of unlisted) {
    const input = inputId(waiting.executionId)
    const parts = inputParts(
      waiting.text,
      waiting.attachments,
      waiting.files,
      waiting.uploads,
    )
    if (parts.length > 0)
      messages.push({
        id: input,
        role: "user",
        at: seen(input),
        parts,
        // Waiting, it is labelled as it will be once it is a turn (D-H).
        ...writtenBy(waiting.app, waiting.agent, waiting.plugin),
        ...nudgeOf(waiting.executionId, waiting.text),
        waiting: true,
      })
    pushUnreadable(unreadable.byWaiting.get(waiting.executionId) ?? [])
    pushNotes(notes.byWaiting.get(waiting.executionId) ?? [])
    pushHandoffs(switches.byWaiting.get(waiting.executionId) ?? [])
  }
  if (view.unreadableTruncated)
    messages.push({
      id: unreadableOverflowId,
      role: "unreadable-overflow",
      at: seen(unreadableOverflowId),
      parts: [],
    })
  const latestTurn = view.messages.at(-1)
  const history = historyExtent(view)
  // What runs is the tool and its exact input; why is the provider's title
  // for it. The view lists a review by its key; what it shows is read from
  // its live owner, and the card offers no answer until then (`loading`).
  const approvals: readonly Approval[] =
    view.permissions.length === 0
      ? emptyApprovals
      : view.permissions.map((entry): Approval => {
          const detail = details.find((each) => each.entry.review === entry.review)
          const asked = detail?.state === "loaded" ? detail.shown : undefined
          const why = asked && askedReason(asked.toolName, asked.argumentsJson)
          return !asked
            ? {
                id: approvalId(entry),
                command: entry.toolName,
                loading: detail?.state === "failed" ? "failed" : "reading",
                reason: "",
                origin:
                  entry.origin === "app"
                    ? { kind: "app", server: "", tool: entry.toolName }
                    : { kind: "agent" },
                options: [],
                ask: "tool",
              }
            : {
                id: approvalId(entry),
                command: `${asked.toolName} ${asked.argumentsJson}`,
                reason: asked.title,
                ...(why === undefined ? {} : { why }),
                origin: approvalOrigins[asked.origin.kind](asked.origin),
                options: approvalOptions(asked),
                ask: asked.ask,
                ...(asked.browser ? { browser: browserAsk(asked.browser) } : {}),
                ...(asked.publish ? { publish: publishAsk(asked.publish) } : {}),
                deadline: asked.deadline && {
                  waitMs: asked.deadline.waitMs,
                  dueAtMs: clientDueAtMs(
                    asked.deadline.dueAtMs,
                    view.serverNowMs,
                    receivedAtMs,
                  ),
                  effect: asked.deadline.effect,
                  reason: asked.deadline.reason,
                  stopsTurn: asked.deadline.stopsTurn,
                },
              }
        })
  return {
    sessionId: view.conversationId,
    messages,
    ...(view.plan ? { plan: view.plan } : {}),
    ...(plans.length > 0 ? { plans } : {}),
    activity,
    approvals,
    revision,
    agent: view.runtime?.agent,
    model: heldModel(view),
    ...(view.runtime
      ? {
          runtime: {
            workspace: view.runtime.workspace,
            modelName: view.runtime.modelName,
            contextWindowTokens: view.runtime.contextWindowTokens,
          },
        }
      : {}),
    // The view lists them oldest first; Chat context shows the newest first.
    ...(view.artifactsUnread
      ? { publishedUnread: true }
      : {
          published:
            view.artifacts.length === 0
              ? emptyFiles
              : view.artifacts.map(publishedPart).reverse(),
          publishedTotal: view.artifactsTotal,
        }),
    ...(setups.length ? { setups } : {}),
    lease: view.lease && {
      state: view.lease.state,
      environment: view.lease.environment,
      host: view.lease.host,
      cause: view.lease.cause,
      refusal: view.lease.refusal,
    },
    modelControl: modelControlFrom(view),
    access: {
      mode: view.approvalMode,
      modes: view.approvalModes.map((choice) => choice.id),
      ...(view.approvalModeChange
        ? { changing: view.approvalModeChange.requestedMode }
        : {}),
    },
    authenticationRefusal: latestTurn?.authenticationRequired
      ? latestTurn.executionId
      : undefined,
    ...(latestTurn?.authenticationRequired &&
    reportedText(latestTurn.userText) &&
    latestTurn.attachments.length === 0 &&
    latestTurn.files.length === 0 &&
    (latestTurn.uploads ?? []).length === 0
      ? { authenticationRefusalText: latestTurn.userText }
      : {}),
    ...(view.lifecycle.failure?.code === "context_not_restored"
      ? { openingRefused: true as const }
      : {}),
    ...(view.usageLimitAutoContinue === undefined
      ? {}
      : { usageLimitAutoContinue: view.usageLimitAutoContinue }),
    questions: questionsFrom(view.questions, questionDetails),
    interactionNotice: reportedText(view.interactionViewError),
    latestInputId,
    ...(history ? { history } : {}),
    ...(history?.earlier && view.unread ? { unread: view.unread } : {}),
  }
}

/**
 * A terminal status the gateway reported. The mark stays on the message,
 * including a typed authentication refusal: the pane hides a pure refusal's
 * mark only while the sign-in card is showing, and a local retry can hide
 * that card without a new gateway view. Any other status is still running
 * or finished and has no mark. A blank diagnostic is left off; the text
 * itself is not rewritten.
 */
function turnTerminal(
  turn: ConversationView["messages"][number],
): TurnTerminal | undefined {
  const error = reportedText(turn.error)
  switch (turn.status) {
    case "failed":
    case "cancelled":
    case "unresolved":
      if (turn.budgetExhausted)
        return {
          status: turn.status,
          costLimit: {
            scope: turn.budgetExhausted.scope,
            period: turn.budgetExhausted.period,
          },
        }
      return error === undefined
        ? { status: turn.status }
        : { status: turn.status, error }
    case "queued":
    case "running":
    case "completed":
    case "injected":
      return undefined
  }
}

/** The gateway's text when it sent some. Blank is the same as absent. */
function reportedText(value: string | undefined): string | undefined {
  if (value === undefined || value.trim() === "") return undefined
  return value
}

/**
 * Questions the view lists that name an ask and at least one field. One that
 * does not is left out; the rest of the conversation is still shown. The view
 * lists each by its key; all it asks is read from its live owner, and until
 * then the card offers no answer (`loading`).
 */
function questionsFrom(
  entries: readonly ConversationQuestionEntry[],
  details: readonly QuestionDetail[],
): readonly TranscriptQuestion[] {
  if (entries.length === 0) return emptyQuestions
  const questions: TranscriptQuestion[] = []
  const read = new Map(details.map((detail) => [detail.entry.question, detail]))
  for (const entry of entries) {
    const detail = read.get(entry.question)
    if (detail?.state !== "loaded") {
      questions.push({
        key: entry.question,
        loading: detail?.state === "failed" ? "failed" : "reading",
        executionId: "",
        questionId: "",
        message: reportedText(entry.message) ?? "The agent has a question",
        questions: [],
      })
      continue
    }
    const ask = detail.shown
    if (!ask.executionId || !ask.questionId || !reportedText(ask.message)) continue
    const fields = ask.questions.flatMap((question) => {
      if (!question.key || !reportedText(question.prompt)) return []
      const options = question.options.flatMap((option) => {
        if (!option.value || !reportedText(option.label)) return []
        const description = reportedText(option.description ?? undefined)
        return [
          {
            value: option.value,
            label: option.label,
            ...(description === undefined ? {} : { description }),
          },
        ]
      })
      if (options.length === 0 && !question.freeText) return []
      const header = reportedText(question.header ?? undefined)
      return [
        {
          key: question.key,
          prompt: question.prompt,
          ...(header === undefined ? {} : { header }),
          multiSelect: question.multiSelect,
          freeText: question.freeText,
          required: question.required,
          options,
        },
      ]
    })
    if (fields.length === 0) continue
    questions.push({
      key: ask.question,
      executionId: ask.executionId,
      questionId: ask.questionId,
      message: ask.message,
      questions: fields,
    })
  }
  return questions.length === 0 ? emptyQuestions : questions
}
