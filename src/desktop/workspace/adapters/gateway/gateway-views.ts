import {
  type BrowserAsk,
  type PublishAsk,
  answerRuns,
  isViewCall,
  joinedByTurn,
  referencedContent,
  type AgentSource,
  type UploadedFileReference,
  historyExtent,
  placeNotes,
  placePublished,
  shownNote,
  usageLimitOnClientClock,
  nudgeNames,
  offeredChoices,
  wordsAlone,
} from "../../../../conversation"
import {
  clientDueAtMs,
  type AgentsListResult,
  type SessionAgentSource,
  type SessionMessageMcpApp,
  type ImageAttachment,
  type LinkedFile,
  type SessionPermission,
  type SessionReviewEntry,
  type SessionQuestionEntry,
  type QuestionDetail,
  type ReviewDetail,
  type SessionSummary as SessionRow,
  type SessionTool,
  type SessionView,
  type Project as WireChannel,
  type OwnerAsk as WireOwnerAsk,
} from "@nessa/client/internal"
import { isPlanCall, viewsOnClient } from "../../../../conversation"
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
import {
  stepActive,
  type Approval,
  type ApprovalChoice,
  type ApprovalOption,
  type ApprovalOrigin,
  type Handoff,
  type Message,
  type MessageApp,
  type FilePart,
  type Part,
  type Transcript,
  type TranscriptQuestion,
  type TranscriptUnread,
  type TurnMessage,
  type TurnTerminal,
} from "../../model/transcript"
import { inputId, replyId } from "../../model/message-turn"
import { isScreeningAsk } from "../../model/waiting-decisions"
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
import { askedReason, withoutMarkers } from "../../../../conversation"
import { toolStep } from "./gateway-steps"
import { gatewayToolWidget } from "./tool-widget"

const emptyModelControl: ModelControl = Object.freeze({})
const nextTurnModelControl: ModelControl = Object.freeze({ effect: "nextTurn" })
const subsequentResponsesModelControl: ModelControl = Object.freeze({
  effect: "subsequentResponses",
})
const emptyApprovals: readonly Approval[] = Object.freeze([])
const emptyFiles: readonly FilePart[] = Object.freeze([])
const emptyQuestions: readonly TranscriptQuestion[] = Object.freeze([])

function modelControlFrom(view: SessionView): ModelControl {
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

export const gatewaySection: Section = { id: "gateway", name: "Nessa" }

export const gatewayChannel: Channel = {
  id: DEFAULT_CHANNEL_ID,
  name: "No project",
  sectionId: gatewaySection.id,
  private: false,
  topic: "",
}

const defaultChannelId = "default"

export function channelIdFrom(gatewayId: string | undefined): string {
  return gatewayId === undefined || gatewayId === defaultChannelId
    ? gatewayChannel.id
    : gatewayId
}

export function gatewayChannelId(channelId: string): string | undefined {
  return channelId === gatewayChannel.id ? undefined : channelId
}

export function gatewayChannelRef(channelId: string): string {
  return gatewayChannelId(channelId) ?? defaultChannelId
}

function catalogueModel(
  catalog: AgentsListResult | undefined,
  agent: string,
  modelId: string,
): ModelRef | undefined {
  const provider = agentChoice(agent)?.description.catalogProvider
  const listed = catalog?.items
    .find((option) => option.agent === agent)
    ?.models.some((model) => model.modelId === modelId)
  return provider !== undefined && listed ? { provider, modelId } : undefined
}

export function agentStartsOn(
  catalog: AgentsListResult | undefined,
  agent: string,
  modelId: string,
): ModelRef | undefined {
  const entry = catalog?.items.find((option) => option.agent === agent)
  return [modelId, ...(entry?.models.map((option) => option.modelId) ?? [])]
    .map((id) => catalogueModel(catalog, agent, id))
    .find((model) => model !== undefined)
}

function starts(catalog: AgentsListResult): string {
  return JSON.stringify([
    catalog.defaultAgent,
    catalog.items.map((option) => [
      option.agent,
      option.defaultModel,
      option.models.map((model) => model.modelId),
    ]),
  ])
}

export function sameStarts(a: AgentsListResult, b: AgentsListResult): boolean {
  return starts(a) === starts(b)
}

export function gatewayDefaultModel(catalog: AgentsListResult): ModelRef | undefined {
  const agent = catalog.items.find((entry) => entry.agent === catalog.defaultAgent)
  return agent && agentStartsOn(catalog, agent.agent, agent.defaultModel)
}

export function agentStarts(catalog: AgentsListResult): AgentStart[] {
  return catalog.items.flatMap((option) => {
    const model = agentStartsOn(catalog, option.agent, option.defaultModel)
    return model ? [{ agent: option.agent, model }] : []
  })
}

export function runningAgents(channel: Channel, catalog: AgentsListResult): Channel {
  return { ...channel, agents: agentStarts(catalog) }
}

export function startingOn(channel: Channel, startsOn: ModelRef | undefined): Channel {
  const { defaults: _held, ...rest } = channel
  return startsOn
    ? { ...rest, defaults: { model: startsOn, access: channel.access ?? defaultAccess } }
    : rest
}

export function channelFrom(wire: WireChannel, catalog?: AgentsListResult): Channel {
  const coordinator = {
    ...(wire.coordinatorSessionId
      ? { coordinatorConversationId: wire.coordinatorSessionId }
      : {}),
    coordinatorOn: wire.coordinatorOn,
    ownBranches: wire.ownBranches,
  }
  const place = {
    place: {
      ...wire.place,
      twins: wire.place.twins.map((twin) => ({
        ...twin,
        channel: channelIdFrom(twin.project),
      })),
    },
    ...(wire.twinOf
      ? {
          twinOf: {
            gateway: wire.twinOf.gateway,
            channel: channelIdFrom(wire.twinOf.project),
            ...(wire.twinOf.session === undefined ? {} : { chat: wire.twinOf.session }),
          },
        }
      : {}),
  }
  const runs = { agents: catalog ? agentStarts(catalog) : [] }
  const model =
    wire.agent && wire.model
      ? catalog
        ? agentStartsOn(catalog, wire.agent, wire.model)
        : describedModel(wire.agent, wire.model)
      : undefined
  return {
    id: wire.projectId,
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

export interface SummaryContext {
  readonly model: ModelRef
  readonly waitingOnPerson: boolean
  readonly onWindowClock: (gatewayMs: number) => number
  readonly questionDetails?: readonly QuestionDetail[]
}

export function summaryFrom(
  row: SessionRow,
  context: SummaryContext,
): Omit<SessionSummary, "revision"> {
  return {
    id: row.sessionId,
    channelId: channelIdFrom(row.projectId),
    title: row.title ?? "",
    model: context.model,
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

export function askFrom(ask: WireOwnerAsk): OwnerAsk {
  return {
    askId: ask.askId,
    question: ask.question,
    choices: ask.choices.map(
      ({ label, consequence, undo, effort, pros, cons, detail, picks, ...unread }) => ({
        ...(unread satisfies Record<string, never>),
        label,
        consequence,
        ...(undo === undefined ? {} : { undo }),
        ...(effort === undefined ? {} : { effort }),
        ...(pros?.length ? { pros } : {}),
        ...(cons?.length ? { cons } : {}),
        ...(detail === undefined ? {} : { detail }),
        ...(picks === undefined ? {} : { picks }),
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
                  rule: { id: each.rule.id, rev: each.rule.revision },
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

type Said = Omit<SessionSummary, "revision" | "statusWithoutAsk">

const sameField: {
  readonly [K in keyof Required<Said>]: (a: Said[K], b: Said[K]) => boolean
} = {
  id: Object.is,
  access: Object.is,
  ownerName: Object.is,
  away: Object.is,
  channelId: Object.is,
  sideOf: Object.is,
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

export function sameSummary(a: Said, b: Said): boolean {
  return (Object.keys(sameField) as (keyof Said)[]).every((key) =>
    (sameField[key] as (x: unknown, y: unknown) => boolean)(a[key], b[key]),
  )
}

export function runningModel(
  view: SessionView | undefined,
  catalog: AgentsListResult | undefined,
): ModelRef | undefined {
  if (view === undefined) return undefined
  const { agent, model: running } = view
  const runs = catalog?.items.find(
    (option) =>
      option.agent === agent && option.models.some((model) => model.modelId === running),
  )
  return runs && catalogueModel(catalog, runs.agent, running)
}

export function describedModel(agent: string, modelId: string): ModelRef | undefined {
  const provider = agentChoice(agent)?.description.catalogProvider
  return provider === undefined ? undefined : { provider, modelId }
}

export function heldModel(view: SessionView | undefined): ModelRef | undefined {
  return view && describedModel(view.agent, view.model)
}

export function modelFor(
  known: ModelRef | undefined,
  gatewayDefault: ModelRef | undefined,
): ModelRef {
  return known ?? gatewayDefault ?? { provider: "", modelId: "" }
}

export function approvalId(entry: SessionReviewEntry): string {
  return entry.reviewId
}

const approvalChoices: {
  readonly [K in SessionPermission["options"][number]["effect"]]: ApprovalChoice
} = {
  allow: "once",
  deny: "deny",
}

export function remembersAllow(option: SessionPermission["options"][number]): boolean {
  return option.effect === "allow" && option.remembers
}

function approvalOptions(permission: SessionPermission): readonly ApprovalOption[] {
  return offeredChoices(permission.options).map((option) => ({
    id: option.id,
    label: option.label,
    choice: remembersAllow(option) ? "always" : approvalChoices[option.effect],
  }))
}

const approvalOrigins: {
  readonly [K in SessionPermission["origin"]["kind"]]: (
    origin: SessionPermission["origin"],
  ) => ApprovalOrigin
} = {
  harness: () => ({ kind: "agent" }),
  mcpApp: (origin) => ({
    kind: "app",
    server: origin.server ?? "",
    tool: origin.tool ?? "",
  }),
}

function browserAsk(asked: NonNullable<SessionPermission["browser"]>): BrowserAsk {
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

function publishAsk(asked: NonNullable<SessionPermission["publish"]>): PublishAsk {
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

export function reviewOf(id: string): string | null {
  return /^[0-9a-f]{32}$/.test(id) ? id : null
}

export const publishedBeforeId = "/published/before"
export const publishedAfterId = "/published"
export const noteId = (messageId: string) => `/note:${encodeId(messageId)}`
export const unreadableId = (id: string) => `/unreadable:${encodeId(id)}`

function transcriptHandoff(handoff: SessionView["handoffs"][number]): Handoff {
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

export const unreadableOverflowId = "/unreadable-more"

function publishedPart(artifact: SessionView["artifacts"][number]): FilePart {
  return {
    kind: "file",
    artifactId: artifact.artifactId,
    version: artifact.version,
    name: artifact.name,
    ...(artifact.title === undefined ? {} : { title: artifact.title }),
    digest: artifact.digest,
    mediaType: artifact.mediaType,
    size: artifact.size,
  }
}

function writtenBy(
  app: SessionMessageMcpApp | undefined,
  agent: SessionAgentSource | undefined,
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

const withoutMarkerLines = (parts: readonly Part[], writing: boolean): readonly Part[] =>
  parts.flatMap((part, index): Part[] => {
    if (part.kind !== "text") return [part]
    const text = withoutMarkers(part.text, writing && index === parts.length - 1)
    if (text === part.text) return [part]
    return text.trim() ? [{ ...part, text }] : []
  })

interface AnswerPiece {
  readonly id: string
  readonly joined: readonly (readonly SessionView["messages"][number][])[]
  readonly parts: readonly Part[]
}

const partActive = (part: Part) => part.kind === "step" && stepActive(part)

export function transcriptFrom(
  view: SessionView & { readonly unread?: TranscriptUnread },
  revision: number,
  seen: (messageId: string) => number,
  receivedAtMs: number,
  details: readonly ReviewDetail[] = [],
  questionDetails: readonly QuestionDetail[] = [],
): Transcript {
  const tools = new Map(
    view.tools.map((tool) => [JSON.stringify([tool.turnId, tool.toolId]), tool]),
  )
  const listed = new Set(view.messages.map((turn) => turn.turnId))
  const plans = view.messages.flatMap((turn) => (turn.plan ? [turn.plan] : []))
  const plannedTurns = new Set(
    view.messages.flatMap((turn) => (turn.plan ? [turn.turnId] : [])),
  )
  const published = placePublished(view.artifacts, listed)
  const unlisted = view.pending.filter((waiting) => !listed.has(waiting.turnId))
  const waitingIds = unlisted.map((waiting) => waiting.turnId)
  const latestInputId = unlisted.at(-1)?.turnId ?? view.messages.at(-1)?.turnId
  const notes = placeNotes(view.notes, listed, waitingIds)
  const unreadable = placeNotes(view.unreadable, listed, waitingIds)
  const switches = placeNotes(
    view.handoffs.filter((handoff) => handoff.kind !== "fork"),
    listed,
    waitingIds,
  )
  const setups: MachineSetup[] = (view.setup ?? []).map((setup) => ({
    state: setup.state,
    ...(setup.turnId === undefined ? {} : { executionId: setup.turnId }),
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
  const pushHandoffs = (left: readonly SessionView["handoffs"][number][]) => {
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
  const pushNotes = (left: readonly SessionView["notes"][number][]) => {
    for (const note of left) {
      const id = noteId(note.messageId)
      messages.push({ id, role: "note", at: seen(id), parts: [], note: shownNote(note) })
    }
  }
  const pushUnreadable = (left: readonly SessionView["unreadable"][number][]) => {
    for (const part of left) {
      const id = unreadableId(part.id)
      messages.push({
        id,
        role: "unreadable",
        at: seen(id),
        parts: [],
        unreadable: {
          id: part.id,
          ...(part.afterTurnId === undefined ? {} : { afterTurnId: part.afterTurnId }),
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
  const chains = retryChains(view.messages)
  const joinedTurns = joinedByTurn(
    chains.flatMap((chain) => {
      const said = chain[0]
      const newest = chain.at(-1)
      if (!said || !newest) return []
      const shown = inputParts(said.userText, said.attachments, said.files, said.uploads)
      if (shown.length === 0) return []
      const { steeringTarget, steeringOffset } = newest
      return [{ chain, steeringTarget, steeringOffset }]
    }),
    new Set(
      view.messages.flatMap((turn) => (turn.status === "injected" ? [] : [turn.turnId])),
    ),
  )
  const drawnInAnswer = new Set(
    [...joinedTurns.values()].flatMap((list) => list.map(({ chain }) => chain)),
  )
  const pushAfter = (chain: readonly SessionView["messages"][number][]) => {
    for (const { turnId } of chain) {
      pushUnreadable(unreadable.byExecution.get(turnId) ?? [])
      pushNotes(notes.byExecution.get(turnId) ?? [])
      pushHandoffs(switches.byExecution.get(turnId) ?? [])
      for (const joined of joinedTurns.get(turnId) ?? []) pushAfter(joined.chain)
    }
  }
  const pushTurn = (chain: readonly SessionView["messages"][number][]) => {
    const first = chain[0]
    const turn = chain.at(-1)
    if (!first || !turn) return
    const input = inputId(first.turnId)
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
    const nudge = nudgeOf(first.turnId, first.userText)
    const retry =
      stood === undefined || !saidUnderMessage(stood)
        ? stood
        : ownCard || turn.budgetExhausted !== undefined
          ? undefined
          : wordsAlone(first)
            ? { ...stood, resend: first.userText }
            : stood
    const answering = first.artifact?.commentId
      ? answeringTurns(chains, chain)
      : undefined
    const retriedAs =
      chain.length > 1 ? { retriedAs: chain.slice(1).map(({ turnId }) => turnId) } : {}
    const user: TurnMessage = {
      id: input,
      ...retriedAs,
      role: "user",
      at: seen(input),
      turn: first.turn,
      parts: inputParts(first.userText, first.attachments, first.files, first.uploads),
      ...writtenBy(first.mcpApp, first.agent, first.plugin),
      ...nudge,
      ...(retry ? { retry } : {}),
      ...(first.artifact ? { artifact: first.artifact } : {}),
      ...(first.personWords ? { personWords: first.personWords } : {}),
      ...(answering
        ? {
            threadAsk: {
              executions: answering.executions,
              working: !answering.ended,
            },
          }
        : {}),
    }
    const views = viewsOnClient(
      chain.flatMap((attempt) => attempt.views ?? []),
      (at) => clientDueAtMs(at, view.serverNowMs, receivedAtMs),
    )
    let parts: Part[] = []
    const runs: AnswerPiece[] = [{ id: replyId(first.turnId), joined: [], parts }]
    let lastTool: SessionTool | undefined
    let planned: string | undefined
    for (const attempt of chain) {
      if (plannedTurns.has(attempt.turnId)) planned = attempt.turnId
      const attemptWorking = attempt.status === "running" || attempt.status === "queued"
      let attemptStart = parts.length
      for (const run of answerRuns(attempt.parts, joinedTurns.get(attempt.turnId))) {
        const before = run.joined.map((each) => each.chain)
        const latest = before.at(-1)?.[0]
        if (latest) {
          parts = []
          attemptStart = 0
          runs.push({ id: replyId(latest.turnId), joined: before, parts })
        }
        for (const part of run.parts) {
          if (part.answered) parts.push({ kind: "answered", ask: part.answered })
          else if (part.kind === "text" || part.kind === "local_notice") {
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
            const tool = tools.get(JSON.stringify([attempt.turnId, part.toolId]))
            if (!tool) continue
            if (isPlanCall(tool) || isViewCall(tool)) continue
            lastTool = tool
            parts.push(
              toolStep(tool, {
                turnEnded: !attemptWorking,
                serverNowMs: view.serverNowMs,
                receivedAtMs,
              }),
            )
            const widget = gatewayToolWidget(view.sessionId, tool)
            if (widget) parts.push(widget)
          }
        }
      }
      parts.push(...(published.byExecution.get(attempt.turnId) ?? []).map(publishedPart))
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
            executionId: turn.turnId,
            ...(turn.requiredWorkFailed === true
              ? { requiredWorkFailed: true as const }
              : {}),
            ...(usageLimit ? { usageLimit } : {}),
          }
        : undefined
    const answered =
      planned !== undefined ||
      views.length > 0 ||
      runs.some((run) => withoutMarkerLines(run.parts, working).length > 0)
    if (user.parts.length > 0)
      messages.push(marked && !answered ? { ...user, ...marked } : user)
    else if (marked && !answered)
      messages.push({
        id: replyId(first.turnId),
        ...retriedAs,
        role: "agent",
        at: seen(input),
        turn: first.turn,
        parts: [],
        ...marked,
      })
    let ready = chain
      .map((attempt) => readyFor.get(attempt.turnId))
      .filter((each) => each !== undefined)
      .at(-1)
    for (const run of runs) {
      run.joined.forEach(pushTurn)
      const last = run === runs.at(-1)
      const ends =
        last &&
        (planned !== undefined || views.length > 0 || (answered && marked !== undefined))
      const shown = withoutMarkerLines(run.parts, working && last)
      if (shown.length === 0 && !ends) continue
      messages.push({
        id: run.id,
        ...retriedAs,
        role: "agent",
        at: seen(run.id),
        turn: first.turn,
        parts: shown,
        ...(ready ? { setup: ready } : {}),
        ...(working && (last || run.parts.some(partActive))
          ? { working: true as const }
          : {}),
        ...(runs.length > 1
          ? { splitAnswer: { turnId: first.turnId, ended: !working } }
          : {}),
        ...(last && planned !== undefined ? { plan: planned } : {}),
        ...(last && views.length > 0 ? { views } : {}),
        ...(last ? marked : {}),
      })
      ready = undefined
    }
    if (
      working &&
      (view.postsOnly || withoutMarkerLines(parts, true).at(-1)?.kind !== "text")
    )
      activity = { label: lastTool?.title || "Thinking", since: seen(input) }
  }
  for (const chain of chains) {
    if (drawnInAnswer.has(chain)) continue
    pushTurn(chain)
    pushAfter(chain)
  }
  const setting = runningSetup(setups)
  const step = setting?.steps.at(-1)
  if (setting && step)
    activity = {
      label: setupStepLabel(step.step, view.agent),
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
    const input = inputId(waiting.turnId)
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
        ...writtenBy(waiting.mcpApp, waiting.agent, waiting.plugin),
        ...nudgeOf(waiting.turnId, waiting.text),
        waiting: true,
      })
    pushUnreadable(unreadable.byWaiting.get(waiting.turnId) ?? [])
    pushNotes(notes.byWaiting.get(waiting.turnId) ?? [])
    pushHandoffs(switches.byWaiting.get(waiting.turnId) ?? [])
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
  const approvals: readonly Approval[] =
    view.permissions.length === 0
      ? emptyApprovals
      : view.permissions.map((entry): Approval => {
          const detail = details.find((each) => each.entry.reviewId === entry.reviewId)
          const asked = detail?.state === "loaded" ? detail.shown : undefined
          const why = asked && askedReason(asked.toolName, asked.argumentsJson)
          return !asked
            ? {
                id: approvalId(entry),
                command: entry.toolName,
                loading: detail?.state === "failed" ? "failed" : "reading",
                reason: "",
                origin:
                  entry.origin === "mcpApp"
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
    sessionId: view.sessionId,
    messages,
    ...(view.plan ? { plan: view.plan } : {}),
    ...(plans.length > 0 ? { plans } : {}),
    activity,
    approvals,
    revision,
    agent: view.agent,
    model: heldModel(view),
    ...(view.runtime
      ? {
          runtime: {
            workspace: view.runtime.workspace,
            modelName: view.runtime.modelName,
            contextWindowTokens: view.runtime.contextWindowTokens,
            ...(view.usage?.contextUsedTokens === undefined
              ? {}
              : { contextUsedTokens: view.usage.contextUsedTokens }),
            ...(view.usage?.contextSizeTokens === undefined
              ? {}
              : { contextSizeTokens: view.usage.contextSizeTokens }),
          },
        }
      : {}),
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
    ...(view.companions?.length
      ? {
          companions: view.companions.map(({ pluginId, ...companion }) => ({
            appId: pluginId ?? null,
            ...companion,
          })),
        }
      : {}),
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
      ? latestTurn.turnId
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

function turnTerminal(turn: SessionView["messages"][number]): TurnTerminal | undefined {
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

function reportedText(value: string | undefined): string | undefined {
  if (value === undefined || value.trim() === "") return undefined
  return value
}

function questionsFrom(
  entries: readonly SessionQuestionEntry[],
  details: readonly QuestionDetail[],
): readonly TranscriptQuestion[] {
  if (entries.length === 0) return emptyQuestions
  const questions: TranscriptQuestion[] = []
  const read = new Map(details.map((detail) => [detail.entry.questionSetId, detail]))
  for (const entry of entries) {
    const detail = read.get(entry.questionSetId)
    if (detail?.state !== "loaded") {
      questions.push({
        key: entry.questionSetId,
        loading: detail?.state === "failed" ? "failed" : "reading",
        executionId: "",
        questionId: "",
        message: reportedText(entry.message) ?? "The agent has a question",
        questions: [],
      })
      continue
    }
    const ask = detail.shown
    if (!ask.turnId || !ask.questionId || !reportedText(ask.message)) continue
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
      key: ask.questionSetId,
      executionId: ask.turnId,
      questionId: ask.questionId,
      message: ask.message,
      questions: fields,
    })
  }
  return questions.length === 0 ? emptyQuestions : questions
}
