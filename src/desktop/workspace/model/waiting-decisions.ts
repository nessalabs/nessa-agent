import { LOCAL_GATEWAY_ID } from "./gateway-id"
import { isScreeningAsk, screeningLabel } from "../../../conversation"
import type { TranscriptAsked, TranscriptQuestion } from "./transcript"
import {
  agentName,
  agentOf,
  type OwnerAsk,
  type OwnerAskChoice,
  type SessionSummary,
} from "./workspace-index"

export interface QuestionPage {
  readonly key: string
  readonly sourceKey?: string
  readonly executionId: string
  readonly questionId: string
  readonly message: string
  readonly field: TranscriptAsked
  readonly at: number
  readonly of: number
}

export interface WaitingDecision {
  readonly sessionId: string
  readonly item: string
  readonly title: string
  readonly channelId: string
  readonly agent: string
  readonly doing?: string
  readonly ask: OwnerAsk
  readonly page?: QuestionPage
  readonly askedAtMs: number
  readonly blocking: boolean
}

export { isScreeningAsk, screeningLabel }

export function waitingDecisions(
  sessions: readonly SessionSummary[],
): readonly WaitingDecision[] {
  return sessions
    .flatMap((session) => {
      const asker = {
        sessionId: session.id,
        title: session.title,
        channelId: session.channelId,
        agent: agentName(agentOf(session.model)),
        ...(session.now?.trim() ? { doing: session.now.trim() } : {}),
        askedAtMs: session.updatedAt,
        blocking: session.running !== true,
      }
      const asked =
        session.ask !== undefined &&
        session.ask.access === undefined &&
        !isScreeningAsk(session.ask)
          ? [{ ...asker, item: session.ask.askId, ask: session.ask }]
          : []
      return [
        ...asked,
        ...(session.questions ?? []).flatMap((question) =>
          questionPages(question).map((page) => ({
            ...asker,
            item: page.key,
            ask: pageAsk(page),
            page,
          })),
        ),
      ]
    })
    .sort((a, b) => stakesOf(a) - stakesOf(b) || a.askedAtMs - b.askedAtMs)
}

export function questionsWaitingIn(
  listed: readonly Pick<WaitingDecision, "channelId" | "sessionId" | "item">[],
  projectId: string,
): number {
  return new Set(
    listed
      .filter((each) => each.channelId === projectId)
      .map((each) => `${each.sessionId}\u0000${each.item}`),
  ).size
}

export function stakesOf(decision: Pick<WaitingDecision, "blocking" | "ask">): number {
  if (decision.ask.kind === "rule") return 2
  if (!decision.blocking) return 3
  if (decision.ask.stakes === "high") return 0
  if (decision.ask.stakes === "low") return 1
  return suggested(decision.ask)?.undo === "no" ? 0 : 1
}

export interface QueueGroups {
  readonly urgent: readonly WaitingDecision[]
  readonly ruleQuestions: readonly WaitingDecision[]
  readonly calm: readonly WaitingDecision[]
}

export function queueGroups(shown: readonly WaitingDecision[]): QueueGroups {
  const urgent: WaitingDecision[] = []
  const ruleQuestions: WaitingDecision[] = []
  const calm: WaitingDecision[] = []
  for (const each of shown) {
    if (each.ask.kind === "rule") ruleQuestions.push(each)
    else if (each.blocking) urgent.push(each)
    else calm.push(each)
  }
  return { urgent, ruleQuestions, calm }
}

export function questionPages(question: TranscriptQuestion): readonly QuestionPage[] {
  if (question.loading !== undefined) return []
  const key = question.key ?? JSON.stringify([question.executionId, question.questionId])
  return question.questions.map((field, at) => ({
    key,
    ...(question.key === undefined ? {} : { sourceKey: question.key }),
    executionId: question.executionId,
    questionId: question.questionId,
    message: question.message,
    field,
    at,
    of: question.questions.length,
  }))
}

export function pageId(page: Pick<QuestionPage, "key" | "field">): string {
  return JSON.stringify([page.key, page.field.key])
}

function pageAsk(page: QuestionPage): OwnerAsk {
  return {
    askId: pageId(page),
    question: page.field.prompt,
    choices: page.field.options.map((option) => ({
      label: option.label,
      consequence: option.description ?? "",
    })),
    recommended: -1,
    reason: "",
    ...(page.message.trim() === page.field.prompt.trim()
      ? {}
      : { summary: page.message }),
  }
}

export function suggested(ask: OwnerAsk): OwnerAskChoice | undefined {
  return ask.choices[ask.recommended]
}

export function answerText(
  ask: OwnerAsk,
  answer: { readonly choice: number; readonly note?: string } | { readonly own: string },
): string | undefined {
  if ("own" in answer) return answer.own.trim() || undefined
  const choice = ask.choices[answer.choice]
  if (!choice) return undefined
  const note = answer.note?.trim()
  if (!note && choice.picks) return undefined
  return note ? `${choice.label}. ${note}` : choice.label
}

export function toPick(
  ask: OwnerAsk,
  answer: { readonly choice: number; readonly note?: string } | undefined,
): number | undefined {
  if (!answer || answer.note?.trim()) return undefined
  return ask.choices[answer.choice]?.picks ? answer.choice : undefined
}

export function folderWords(folder: {
  readonly path: string
  readonly machineId: string
  readonly machineName: string
}): string {
  const computer =
    folder.machineId === LOCAL_GATEWAY_ID ? "my computer" : folder.machineName
  return `${folder.path} on ${computer}`
}

export function maySendForPerson(choice: OwnerAskChoice | undefined): boolean {
  return choice?.undo === "easy" && choice.picks === undefined
}

export function acceptable(decision: WaitingDecision): boolean {
  return decision.page === undefined && suggested(decision.ask)?.picks === undefined
}

export function acceptedByDefault(decision: WaitingDecision): boolean {
  if (decision.ask.kind === "rule") return false
  return maySendForPerson(suggested(decision.ask))
}

export type OptionFact = "consequence" | "pros" | "cons" | "effort" | "undo"

export function optionFacts(ask: OwnerAsk): readonly OptionFact[] {
  const some = (has: (choice: OwnerAskChoice) => boolean) => ask.choices.some(has)
  const undos = ask.choices.map((choice) => choice.undo)
  const facts: OptionFact[] = ["consequence"]
  if (some((choice) => (choice.pros?.length ?? 0) > 0)) facts.push("pros")
  if (some((choice) => (choice.cons?.length ?? 0) > 0)) facts.push("cons")
  if (some((choice) => choice.effort !== undefined)) facts.push("effort")
  if (undos.every((undo) => undo !== undefined) && new Set(undos).size > 1)
    facts.push("undo")
  return facts
}
