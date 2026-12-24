import { permissionFields, type PermissionTarget } from "../domain/permission-target.js"
import {
  captureQuestionChoices,
  questionFields,
  type QuestionChoice,
  type QuestionTarget,
} from "../domain/question-target.js"
import type {
  SessionMutationResult,
  SessionPermission,
  ReviewsReadParams,
  SessionQuestion,
  QuestionsReadParams,
  SessionSendParams,
  QuestionsAnswerParams,
} from "../generated/product.js"
import type { ProductMethods } from "../generated/product-methods.js"
import type {
  CallOptions,
  OptionsOf,
  ParamsOf,
  Requester,
  ResultOf,
} from "../ports/requester.js"
import { fitsProductShape } from "../protocol/product-shape.js"
import { CallFailed, endedCall, Refusal } from "./call-errors.js"
import { validConversationId } from "./command-arguments.js"
import {
  submissionCall,
  submissionReceipt,
  type ConversationSubmission,
  type PreparedSubmission,
} from "./prepared-submission.js"
import { RequestsInDoubt } from "./requests-in-doubt.js"
import { shownQuestion, shownReview, validShownKey } from "./shown-in-ranges.js"

export type ChatReadOptions = { readonly signal?: AbortSignal }
export type ChatSendOptions = {
  readonly waitsOnWorkspace?: boolean
  readonly signal?: AbortSignal
}

type RememberedMethod =
  | "sessions.send"
  | "sessions.steer"
  | "sessions.setModel"
  | "sessions.setAgent"
  | "sessions.addNote"

type SameRequest = { readonly requestId: string }

type RememberedCall<M extends RememberedMethod> = (
  params: ParamsOf<ProductMethods, M>,
  options: SameRequest & Pick<CallOptions, "signal">,
) => Promise<ResultOf<ProductMethods, M>>

export interface ClientChat {
  send(
    message: PreparedSubmission,
    options?: ChatSendOptions,
  ): Promise<ConversationSubmission>
  setModel: RememberedCall<"sessions.setModel">
  setAgent: RememberedCall<"sessions.setAgent">
  addNote: RememberedCall<"sessions.addNote">
  readReview(
    review: Pick<ReviewsReadParams, "sessionId" | "review">,
    options?: ChatReadOptions,
  ): Promise<SessionPermission>
  readQuestion(
    question: Pick<QuestionsReadParams, "sessionId" | "question">,
    options?: ChatReadOptions,
  ): Promise<SessionQuestion>
  answerReview(target: PermissionTarget, optionId: string): Promise<SessionMutationResult>
  cancelReview(target: PermissionTarget, reason: string): Promise<SessionMutationResult>
  answerQuestion(
    target: QuestionTarget,
    choices: readonly QuestionChoice[] | null,
  ): Promise<SessionMutationResult>
}

function mayHaveHappened(method: string, error: unknown): Refusal | CallFailed {
  if (error instanceof Refusal)
    return new Refusal(error.method, error.code, "unknown", {
      message: error.message,
      listed: error.listed,
      repeated: error.repeated,
      details: error.details,
      runId: error.runId,
      cause: error.cause,
    })
  const { reason, runId, cause } =
    error instanceof CallFailed
      ? error
      : { reason: "lost" as const, runId: undefined, cause: error }
  return new CallFailed(method, reason, "unknown", { runId, cause })
}

const settlesTheChoice = (method: RememberedMethod, error: unknown): boolean =>
  (method === "sessions.setModel" || method === "sessions.setAgent") &&
  error instanceof Refusal &&
  fitsProductShape(error.details, "SessionSelectionErrorDetails")

async function readable<Shown>(method: string, read: Promise<Shown>): Promise<Shown> {
  try {
    return await read
  } catch (cause) {
    throw endedCall(cause) ? cause : new CallFailed(method, "unreadable", "no", { cause })
  }
}

export function clientChat(
  requester: Requester<ProductMethods>,
  ordinaryMs: number,
): ClientChat {
  const doubts = new RequestsInDoubt()
  const remembered = <M extends RememberedMethod>(
    method: M,
    params: ParamsOf<ProductMethods, M> & { readonly conversationId: string },
    options: CallOptions & SameRequest,
    messageId?: string,
  ): Promise<ResultOf<ProductMethods, M>> =>
    doubts.ask(
      {
        conversationId: params.conversationId,
        requestId: options.requestId,
        ...(messageId === undefined ? {} : { messageId }),
      },
      () => requester.request(method, params, options as OptionsOf<ProductMethods, M>),
      (error, inDoubt) =>
        endedCall(error) && (!inDoubt || settlesTheChoice(method, error))
          ? error
          : mayHaveHappened(method, error),
    )
  return Object.freeze<ClientChat>({
    async send(message: PreparedSubmission, options: ChatSendOptions = {}) {
      const { method, params } = submissionCall(message)
      const { requestId, ...sent } = params
      const receipt = await remembered(
        method,
        sent as unknown as Omit<SessionSendParams, "requestId">,
        {
          requestId,
          signal: options.signal,
          ...(options.waitsOnWorkspace === true ? {} : { timeoutMs: ordinaryMs }),
        },
        message.executionId,
      )
      return submissionReceipt(message, receipt)
    },
    setModel: async (params, { requestId, signal }) =>
      remembered("sessions.setModel", params, { requestId, signal }),
    setAgent: async (params, { requestId, signal }) =>
      remembered("sessions.setAgent", params, { requestId, signal }),
    addNote: async (params, { requestId, signal }) =>
      remembered("sessions.addNote", params, { requestId, signal }),
    async readReview(
      { sessionId: id, reviewId: key }: Pick<ReviewsReadParams, "sessionId" | "review">,
      { signal }: ChatReadOptions = {},
    ) {
      const method = "reviews.read"
      const conversationId = validConversationId(id)
      const review = validShownKey(key)
      return readable(
        method,
        shownReview(review, (range) =>
          requester.request(
            method,
            { sessionId: conversationId, reviewId: review, ...range },
            { signal },
          ),
        ),
      )
    },
    async readQuestion(
      {
        sessionId: id,
        questionSetId: key,
      }: Pick<QuestionsReadParams, "sessionId" | "question">,
      { signal }: ChatReadOptions = {},
    ) {
      const method = "questions.read"
      const conversationId = validConversationId(id)
      const question = validShownKey(key)
      return readable(
        method,
        shownQuestion(question, (range) =>
          requester.request(
            method,
            { sessionId: conversationId, questionSetId: question, ...range },
            { signal },
          ),
        ),
      )
    },
    async answerReview(target: PermissionTarget, optionId: string) {
      return requester.request("reviews.answer", {
        ...permissionFields(target, optionId),
        optionId,
      })
    },
    async cancelReview(target: PermissionTarget, reason: string) {
      return requester.request("reviews.cancel", {
        ...permissionFields(target),
        reason,
      })
    },
    async answerQuestion(
      target: QuestionTarget,
      choices: readonly QuestionChoice[] | null,
    ) {
      const chosen = captureQuestionChoices(choices)
      return requester.request("questions.answer", {
        ...questionFields(target, chosen),
        choices: chosen as QuestionsAnswerParams["choices"],
      })
    },
  })
}
