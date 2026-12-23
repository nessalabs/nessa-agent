import type {
  AgentsDescribeResult,
  AgentLaunchSource,
  AgentsListResult,
  AgentsApplyLaunchSourcesResult,
  AgentsSetLaunchSourceResult,
  AgentsRecheckRuntimesResult,
  AgentsRuntimeStatusResult,
  AgentsSetEnabledResult,
  AgentsSetExecutablePathResult,
  AgentsSetNativeHooksResult,
  NativeHooksAgent,
} from "../generated/product.js"
import { ProductMethod } from "../generated/product.js"
import type { RpcRequester } from "../ports/session-port.js"
import {
  agentsDescribe,
  agentsRecheckRuntimes,
  agentsRuntimeStatus,
  agentsSetEnabled,
  agentsSetExecutablePath,
  executablePath,
  runtimeRequestId,
  agentsList,
  agentsApplyLaunchSources,
  agentsSetLaunchSource,
  agentsSetNativeHooks,
  launchSourceRequestId,
  nativeHooksRequestId,
} from "../protocol/agents-validate.js"
import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import { checkedChange } from "../protocol/product-shape.js"
import { checkedRequests } from "./checked-requests.js"

export type AgentEnablementChoice =
  { readonly enabled: true; readonly launchDigest: string } | { readonly enabled: false }

/** Configured agent and model choices published by the authenticated gateway. */
export type AgentsApi = {
  /** Read the gateway's current choices. Each model carries its verified presets. */
  list(): Promise<AgentsListResult>
  follow(options?: Omit<FollowOptions, "after">): Following<AgentsListResult>
  /** Read every agent this gateway's build knows, with its facts, in listing
   * order. Surfaces read agent facts only from this answer. */
  describe(): Promise<AgentsDescribeResult>
  runtimeStatus(): Promise<AgentsRuntimeStatusResult>
  recheckRuntimes(requestId: string, agent?: string): Promise<AgentsRecheckRuntimesResult>
  setExecutablePath(
    agent: string,
    path: string | null,
    requestId: string,
  ): Promise<AgentsSetExecutablePathResult>
  setEnabled(
    agent: string,
    choice: AgentEnablementChoice,
    requestId: string,
  ): Promise<AgentsSetEnabledResult>
  /**
   * Allow or restore suppression of one harness's own hooks. The next launch
   * omits Nessa's suppression request when `enabled` is true. OpenCode is not
   * a value of `agent`. A lost response does not undo the change; list again
   * before retrying. The result's `enabled` is the choice now in effect, not
   * an echo: a retry after a later change reports that later choice. `requestId` must be well-formed Unicode within the
   * product schema's bound. The gateway retains this attempt with
   * authenticated audit attribution. When enabled, a hook can deny or change
   * a tool call before Nessa asks.
   */
  setNativeHooks(
    agent: NativeHooksAgent,
    enabled: boolean,
    requestId: string,
  ): Promise<AgentsSetNativeHooksResult>
  /**
   * Store which program an agent starts from: its own, or its mock. The
   * running gateway keeps what it started with; the stored choice applies
   * after it restarts. `list()` shows both. A retry reuses `requestId`; a
   * new choice needs a new one.
   */
  setLaunchSource(
    agent: string,
    source: AgentLaunchSource,
    requestId: string,
  ): Promise<AgentsSetLaunchSourceResult>
  /**
   * Restart the gateway so each agent starts from its stored launch source,
   * when one started from another. `restarting` false: nothing was owed.
   */
  applyLaunchSources(requestId: string): Promise<AgentsApplyLaunchSourcesResult>
}

export function createAgentsApi(port: RpcRequester, follower: Follower): AgentsApi {
  const session = checkedRequests(port)
  return {
    runtimeStatus: async () =>
      agentsRuntimeStatus(await session.request(ProductMethod.AgentsRuntimeStatus, {})),
    recheckRuntimes: async (requestId, agent) =>
      agentsRecheckRuntimes(
        await session.request(ProductMethod.AgentsRecheckRuntimes, {
          ...(agent === undefined ? {} : { agent }),
          requestId: runtimeRequestId(requestId),
        }),
      ),
    setExecutablePath: async (agent, path, requestId) =>
      agentsSetExecutablePath(
        await session.request(ProductMethod.AgentsSetExecutablePath, {
          agent,
          path: executablePath(path),
          requestId: runtimeRequestId(requestId),
        }),
        { agent },
      ),
    setEnabled: async (agent, choice, requestId) =>
      agentsSetEnabled(
        await session.request(ProductMethod.AgentsSetEnabled, {
          agent,
          ...choice,
          requestId: runtimeRequestId(requestId),
        }),
        { agent },
      ),
    describe: async () =>
      agentsDescribe(await session.request(ProductMethod.AgentsDescribe, {})),
    follow: (options) =>
      follower.follow(
        {
          method: ProductMethod.AgentsFollow,
          params: {},
          read: (change) => agentsList(checkedChange("agents.follow", change)),
        },
        options,
      ),
    list: async () => agentsList(await session.request(ProductMethod.AgentsList, {})),
    setNativeHooks: async (agent, enabled, requestId) =>
      agentsSetNativeHooks(
        await session.request(ProductMethod.AgentsSetNativeHooks, {
          agent,
          enabled,
          requestId: nativeHooksRequestId(requestId),
        }),
        { agent, requestId },
      ),
    setLaunchSource: async (agent, source, requestId) =>
      agentsSetLaunchSource(
        await session.request(ProductMethod.AgentsSetLaunchSource, {
          agent,
          source,
          requestId: launchSourceRequestId(requestId),
        }),
      ),
    applyLaunchSources: async (requestId) =>
      agentsApplyLaunchSources(
        await session.request(ProductMethod.AgentsApplyLaunchSources, {
          requestId: launchSourceRequestId(requestId),
        }),
      ),
  }
}
