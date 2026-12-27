/**
 * The decisions waiting on the person across every chat: the queue the
 * Decisions view works through. Each is a chat whose list row carries an
 * agent's ask (`SessionSummary.ask`), so the gateway's list is the one
 * authority: a decision leaves the queue when the list says nothing is asked
 * there any more, never because the window guessed it was answered.
 *
 * A question an agent asked with its own question tool is here too, one page
 * per thing it asks (`SessionSummary.questions`), once all it asks is read.
 * The person decides each page; one answer goes to the whole question when
 * every page is decided (`docs/state/services/desktop/workspace/question-pages.md`).
 *
 * An access request is not here: it is answered on its red card in the chat,
 * where Approve raises the chat's access first.
 */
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

/** One thing a question asks, as its own page. */
export interface QuestionPage {
  /** The question's identity here: its own key, else its execution and ask. */
  readonly key: string
  /** The source's own key for it, which its answer names, when it gave one. */
  readonly sourceKey?: string
  readonly executionId: string
  readonly questionId: string
  /** The agent's message the question came with. */
  readonly message: string
  readonly field: TranscriptAsked
  /** Where the page is among the question's pages, from 0, and how many there are. */
  readonly at: number
  readonly of: number
}

export interface WaitingDecision {
  readonly sessionId: string
  /**
   * What one answer goes to: the ask itself (`ask.askId`), or the whole
   * question a page belongs to (`page.key`). Sends, flights and what was
   * decided are kept by it.
   */
  readonly item: string
  /** The chat's title, which names what the decision blocks. */
  readonly title: string
  readonly channelId: string
  /** The asking agent's name as people say it. */
  readonly agent: string
  /** What the agent is doing, in the source's words, when it said. */
  readonly doing?: string
  /** For a page: the thing it asks, in the shape of an ask, with no suggestion. */
  readonly ask: OwnerAsk
  readonly page?: QuestionPage
  /**
   * When the chat last changed. While it waits on the person nothing else
   * happens in it, so this is when the agent asked.
   */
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

/** A question's pages, once all it asks is read; none while it loads. */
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

/** A page's id: unique among every page and ask, as its question's key is. */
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

/** The choice the agent suggests, when its index names one. */
export function suggested(ask: OwnerAsk): OwnerAskChoice | undefined {
  return ask.choices[ask.recommended]
}

/**
 * What the person's answer says, as their own message: a choice's label, or
 * the label, ". " and a note, which the gateway still reads as that choice;
 * or, for an answer in their own words, those words alone. Undefined when
 * there is nothing to send.
 */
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

/**
 * Whether Accept all starts with a decision ticked: only when the suggested
 * choice is easy to undo. One that is costly to take back, can't be undone,
 * or whose agent did not say, is left for the person to tick, since a slip
 * in a bulk answer should only ever cost an undo.
 */
export function acceptedByDefault(decision: WaitingDecision): boolean {
  if (decision.ask.kind === "rule") return false
  return maySendForPerson(suggested(decision.ask))
}

/**
 * The facts a decision's options can be compared on, each only when the
 * agent said it for some choice: a row the same blank on every column tells
 * the person nothing. Undo shows only when it differs between the choices,
 * as on the chat's card (`undoDiffers`).
 */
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
