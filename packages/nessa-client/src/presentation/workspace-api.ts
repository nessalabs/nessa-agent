import { ProductMethod } from "../generated/product.js"
import type {
  WorkspaceAnswerParams,
  WorkspaceAnswerResult,
  WorkspacePublishResult,
  WorkspaceWindow,
} from "../generated/product.js"
import type { RpcRequester } from "../application/session-port.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * What the window shows, told to the gateway so the person's agents can read
 * the space they share (`read_window`). The gateway keeps one window per
 * connection, only while it is open: a connection that comes back publishes
 * again.
 */
export type WorkspaceApi = {
  /**
   * Replace this connection's window with `window`, or withdraw it when
   * `window` is absent. `windowId` is the window's own UUID, the same on each
   * of its connections, so a connection it left behind is replaced rather
   * than read as a second window. `revision` counts the window's
   * publications: one lower than the revision held changes nothing and says
   * `applied: false`.
   */
  publish(
    windowId: string,
    revision: number,
    window?: WorkspaceWindow,
  ): Promise<WorkspacePublishResult>
  /**
   * Answer a `workspace.command` the gateway sent this connection's window:
   * applied or unchanged with the revision that shows it, or refused with
   * its code. `settled` is false when nobody waits for it any more.
   */
  answer(answer: WorkspaceAnswerParams): Promise<WorkspaceAnswerResult>
}

export function createWorkspaceApi(port: RpcRequester): WorkspaceApi {
  const session = checkedRequests(port)
  return {
    publish: async (windowId, revision, window) =>
      workspacePublishResult(
        await session.request(
          ProductMethod.WorkspacePublish,
          window === undefined ? { windowId, revision } : { windowId, revision, window },
        ),
      ),
    answer: async (answer) =>
      workspaceAnswerResult(await session.request(ProductMethod.WorkspaceAnswer, answer)),
  }
}

function workspaceAnswerResult(value: unknown): WorkspaceAnswerResult {
  return value as WorkspaceAnswerResult
}

function workspacePublishResult(value: unknown): WorkspacePublishResult {
  return value as WorkspacePublishResult
}
