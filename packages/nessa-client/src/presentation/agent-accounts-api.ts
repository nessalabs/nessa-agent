import type {
  AgentAccount,
  AgentAccountKind,
  AgentAccountListResult,
  AgentAccountSignInCommandResult,
} from "../generated/product.js"
import { ProductMethod } from "../generated/product.js"
import type { RpcRequester } from "../application/session-port.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The agent accounts on this gateway: `default` for every agent, and the
 * calling person's own accounts. Every answer is checked against the
 * product schema before it is returned.
 */
export type AgentAccountsApi = {
  /** Every account the caller may run chats on, default first per agent. */
  list(): Promise<AgentAccountListResult>
  /**
   * Add an account of a kind the agent's descriptor offers, other than
   * default. A retry with the same `requestId` answers the account the first
   * attempt made; the same id for another label, kind or agent is refused
   * invalid_request. A taken label is refused label_taken.
   */
  add(
    agent: string,
    label: string,
    kind: AgentAccountKind,
    requestId: string,
  ): Promise<AgentAccount>
  /**
   * Rename an account, default included, at the revision the caller read.
   * A moved revision is refused revision_conflict, a taken label label_taken.
   */
  rename(
    agent: string,
    id: string,
    label: string,
    expectedRevision: number,
  ): Promise<AgentAccount>
  /** Make an active account the caller's default for its agent. */
  setDefault(agent: string, id: string): Promise<void>
  /**
   * Keep the key of the caller's own active API key account, at the revision
   * the caller read. The key is never answered back. A retry with the same
   * `requestId` answers the account the first attempt changed; the same id
   * with another key is refused invalid_request.
   */
  setKey(
    agent: string,
    id: string,
    key: string,
    expectedRevision: number,
    requestId: string,
  ): Promise<AgentAccount>
  /**
   * The agent's own sign-in for the caller's active folder account: its
   * program, arguments, and the variable that points it at the account's
   * folder. Run it in a terminal on the machine this gateway runs on. A
   * gateway with no program for the agent refuses agent_not_installed.
   */
  signInCommand(agent: string, id: string): Promise<AgentAccountSignInCommandResult>
  /**
   * Remove the caller's own account at the revision they read. It is
   * answered `removing` at once; chats on it are stopped, its sign-out runs,
   * then its folder or key and its row go, and the next list no longer has
   * it. A retry on an account being removed answers it as it is.
   */
  remove(agent: string, id: string, expectedRevision: number): Promise<AgentAccount>
}

export function createAgentAccountsApi(port: RpcRequester): AgentAccountsApi {
  const session = checkedRequests(port)
  return {
    list: async () =>
      (await session.request(
        ProductMethod.AgentAccountList,
        {},
      )) as AgentAccountListResult,
    add: async (agent, label, kind, requestId) =>
      (await session.request(ProductMethod.AgentAccountAdd, {
        agent,
        label,
        kind,
        requestId,
      })) as AgentAccount,
    rename: async (agent, id, label, expectedRevision) =>
      (await session.request(ProductMethod.AgentAccountRename, {
        agent,
        id,
        label,
        expectedRevision,
      })) as AgentAccount,
    setDefault: async (agent, id) => {
      await session.request(ProductMethod.AgentAccountSetDefault, { agent, id })
    },
    setKey: async (agent, id, key, expectedRevision, requestId) =>
      (await session.request(ProductMethod.AgentAccountSetKey, {
        agent,
        id,
        key,
        expectedRevision,
        requestId,
      })) as AgentAccount,
    signInCommand: async (agent, id) =>
      (await session.request(ProductMethod.AgentAccountSignInCommand, {
        agent,
        id,
      })) as AgentAccountSignInCommandResult,
    remove: async (agent, id, expectedRevision) =>
      (await session.request(ProductMethod.AgentAccountRemove, {
        agent,
        id,
        expectedRevision,
      })) as AgentAccount,
  }
}
