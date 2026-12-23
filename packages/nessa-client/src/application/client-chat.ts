import { permissionFields, type PermissionTarget } from "../domain/permission-target.js"
import {
  captureQuestionChoices,
  questionFields,
  type QuestionChoice,
  type QuestionTarget,
} from "../domain/question-target.js"
import type {
  ConversationMutationResult,
  ConversationPermission,
  ConversationPermissionReviewParams,
  ConversationQuestion,
  ConversationQuestionReviewParams,
  ConversationSendParams,
  ConversationAnswerQuestionParams,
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
import { CallFailed, Refusal } from "./call-errors.js"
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
  | "conversation.send"
  | "conversation.steer"
  | "conversation.setModel"
  | "conversation.switchAgent"
  | "conversation.message"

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
  setModel: RememberedCall<"conversation.setModel">
  setAgent: RememberedCall<"conversation.switchAgent">
  addNote: RememberedCall<"conversation.message">
  readReview(
    review: Pick<ConversationPermissionReviewParams, "conversationId" | "review">,
    options?: ChatReadOptions,
  ): Promise<ConversationPermission>
  readQuestion(
    question: Pick<ConversationQuestionReviewParams, "conversationId" | "question">,
    options?: ChatReadOptions,
  ): Promise<ConversationQuestion>
  answerReview(
    target: PermissionTarget,
    optionId: string,
  ): Promise<ConversationMutationResult>
  cancelReview(
    target: PermissionTarget,
    reason: string,
  ): Promise<ConversationMutationResult>
  answerQuestion(
    target: QuestionTarget,
    choices: readonly QuestionChoice[] | null,
  ): Promise<ConversationMutationResult>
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

const ended = (error: unknown): error is Refusal | CallFailed =>
  error instanceof Refusal || error instanceof CallFailed

const settlesTheChoice = (method: RememberedMethod, error: unknown): boolean =>
  (method === "conversation.setModel" || method === "conversation.switchAgent") &&
  error instanceof Refusal &&
  fitsProductShape(error.details, "ConversationSelectionErrorDetails")

async function readable<Shown>(method: string, read: Promise<Shown>): Promise<Shown> {
  try {
    return await read
  } catch (cause) {
    throw ended(cause) ? cause : new CallFailed(method, "unreadable", "no", { cause })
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
        ended(error) && (!inDoubt || settlesTheChoice(method, error))
          ? error
          : mayHaveHappened(method, error),
    )
  return Object.freeze<ClientChat>({
    async send(message: PreparedSubmission, options: ChatSendOptions = {}) {
      const { method, params } = submissionCall(message)
      const { requestId, ...sent } = params
      const receipt = await remembered(
        method,
        sent as unknown as Omit<ConversationSendParams, "requestId">,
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
      remembered("conversation.setModel", params, { requestId, signal }),
    setAgent: async (params, { requestId, signal }) =>
      remembered("conversation.switchAgent", params, { requestId, signal }),
    addNote: async (params, { requestId, signal }) =>
      remembered("conversation.message", params, { requestId, signal }),
    async readReview(
      {
        conversationId: id,
        review: key,
      }: Pick<ConversationPermissionReviewParams, "conversationId" | "review">,
      { signal }: ChatReadOptions = {},
    ) {
      const method = "conversation.permissionReview"
      const conversationId = validConversationId(id)
      const review = validShownKey(key)
      return readable(
        method,
        shownReview(review, (range) =>
          requester.request(method, { conversationId, review, ...range }, { signal }),
        ),
      )
    },
    async readQuestion(
      {
        conversationId: id,
        question: key,
      }: Pick<ConversationQuestionReviewParams, "conversationId" | "question">,
      { signal }: ChatReadOptions = {},
    ) {
      const method = "conversation.questionReview"
      const conversationId = validConversationId(id)
      const question = validShownKey(key)
      return readable(
        method,
        shownQuestion(question, (range) =>
          requester.request(method, { conversationId, question, ...range }, { signal }),
        ),
      )
    },
    async answerReview(target: PermissionTarget, optionId: string) {
      return requester.request("conversation.answer", {
        ...permissionFields(target, optionId),
        optionId,
      })
    },
    async cancelReview(target: PermissionTarget, reason: string) {
      return requester.request("conversation.cancel", {
        ...permissionFields(target),
        reason,
      })
    },
    async answerQuestion(
      target: QuestionTarget,
      choices: readonly QuestionChoice[] | null,
    ) {
      const chosen = captureQuestionChoices(choices)
      return requester.request("conversation.answerQuestion", {
        ...questionFields(target, chosen),
        choices: chosen as ConversationAnswerQuestionParams["choices"],
      })
    },
  })
}
