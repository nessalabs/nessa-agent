import "../protocol/product-shapes-at-once.js"
import { Calls } from "../application/calls.js"
import { longestWait } from "../domain/method-waits.js"
import { clientChat, type ClientChat } from "../application/client-chat.js"
import type { Applied } from "../domain/model/call.js"
import { productMethodRules } from "../generated/product-method-rules.js"
import type { ProductMethods } from "../generated/product-methods.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import type { Link, RequestSender } from "../ports/connection.js"
import type { ParamsOf, ResultOf } from "../ports/requester.js"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { clientGroups, type ClientGroups } from "../presentation/client-groups.js"
import { checkedAnswer } from "../protocol/answer-rules.js"
import { productListsCode } from "../protocol/product-shape.js"

type Sent<M extends keyof ProductMethods> = ParamsOf<ProductMethods, M> &
  (ProductMethods[M] extends { requestId: true }
    ? { readonly requestId: string }
    : object)

export type Answers = {
  [M in keyof ProductMethods]?: (
    params: Sent<M>,
  ) => ResultOf<ProductMethods, M> | Promise<ResultOf<ProductMethods, M>>
}

export type Asked = { readonly method: string; readonly params: unknown }

export type AnsweringClient = {
  readonly calls: ClientGroups
  readonly chat: ClientChat
  readonly client: ClientGroups & { readonly chat: ClientChat }
  readonly asked: readonly Asked[]
}

export const refusing = (
  code: string,
  facts: { readonly applied?: Applied; readonly details?: unknown } = {},
): NessaRpcError =>
  new NessaRpcError(
    code,
    `refused: ${code}`,
    facts.details,
    undefined,
    facts.applied ?? "no",
  )

export const losing = (): NessaConnectionClosedError =>
  new NessaConnectionClosedError(1006, "")

export const offline = (): RetryableConnectError =>
  new RetryableConnectError("The connection is down")

const ordinaryMs = 30_000

const unhandled = (mistake: unknown): void => {
  void Promise.reject(mistake)
}

export function answeringClient(
  answers: Answers,
  report: (mistake: unknown) => void = unhandled,
): AnsweringClient {
  const asked: Asked[] = []
  let requests = 0
  const sender: RequestSender = {
    send(method, params, hear) {
      const answer = Object.hasOwn(answers, method)
        ? (answers as Record<string, (params: unknown) => unknown>)[method]
        : undefined
      if (!answer) {
        const mistake = new Error(`The test answers no ${method}`)
        report(mistake)
        throw mistake
      }
      asked.push({ method, params })
      void Promise.resolve()
        .then(() => answer(params))
        .then(
          (payload) => hear({ type: "answered", payload }),
          (error: unknown) => {
            if (error instanceof NessaRpcError) return hear({ type: "refused", error })
            if (error instanceof NessaConnectionClosedError)
              return hear({ type: "lost", error })
            if (error instanceof RetryableConnectError)
              return hear({ type: "not_sent", reason: "not_connected", error })
            report(error)
            const failed = new NessaRpcError("test_answer_failed", String(error))
            hear({ type: "refused", error: failed })
          },
        )
      return { runId: `run-${asked.length}`, forget: () => {} }
    },
  }
  const link: Link = {
    status: "connected",
    peer: { gatewayId: "gateway", organizationId: "organization", principalId: "person" },
    sender,
  }
  const requester = new Calls<ProductMethods>({
    connection: { look: () => link, onChange: () => () => {}, onEvent: () => () => {} },
    clock: { after: () => () => {} },
    ids: { requestId: () => `request-${++requests}` },
    rules: productMethodRules,
    listsCode: productListsCode,
    timeoutMs: ordinaryMs,
    longestWait,
    readAnswer: checkedAnswer,
  })
  const calls = clientGroups(requester)
  const chat = clientChat(requester, ordinaryMs)
  return {
    calls,
    chat,
    client: Object.freeze({ ...calls, chat }),
    asked,
  }
}
