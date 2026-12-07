import type {
  AgentInstallOptionsResult,
  AgentInstallResult,
  AgentsDescribeResult,
  AgentLaunchSource,
  AgentsListResult,
  AgentsApplyLaunchSourcesResult,
  AgentsSetLaunchSourceResult,
  AgentsSetNativeHooksResult,
  InstallableAgent,
  NativeHooksAgent,
} from "../generated/product.js"
import { ProductMethod } from "../generated/product.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  agentInstallOptions,
  agentInstallResult,
  agentInstallRequestId,
  agentsDescribe,
  agentsList,
  agentsApplyLaunchSources,
  agentsSetLaunchSource,
  agentsSetNativeHooks,
  launchSourceRequestId,
  nativeHooksRequestId,
} from "../protocol/agents-validate.js"
import { checkedRequests } from "./checked-requests.js"

/** Configured agent and model choices published by the authenticated gateway. */
export type AgentsApi = {
  /** Read the gateway's current choices. Each model carries its verified presets. */
  list(): Promise<AgentsListResult>
  /** Read every agent this gateway's build knows, with its facts, in listing
   * order. Surfaces read agent facts only from this answer. */
  describe(): Promise<AgentsDescribeResult>
  /** Read supported native downloads and current managed installation state. */
  installOptions(): Promise<AgentInstallOptionsResult>
  /** Download the pinned runtime on explicit request. A lost response does not
   * cancel installation; refresh installOptions before making a new attempt.
   * requestId must be well-formed Unicode and satisfy the product schema's nonempty UTF-8 byte bound
   * published by AgentInstallParams; invalid IDs are rejected before sending.
   * The gateway retains this attempt ID with authenticated audit attribution.
   */
  install(agent: InstallableAgent, requestId: string): Promise<AgentInstallResult>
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

export function createAgentsApi(port: RpcRequester): AgentsApi {
  const session = checkedRequests(port)
  return {
    installOptions: async () =>
      agentInstallOptions(await session.request(ProductMethod.AgentsInstallOptions, {})),
    install: async (agent, requestId) =>
      agentInstallResult(
        await session.request(
          ProductMethod.AgentsInstall,
          { agent, requestId: agentInstallRequestId(requestId) },
          { atLeastMs: 46 * 60 * 1000 },
        ),
      ),
    describe: async () =>
      agentsDescribe(await session.request(ProductMethod.AgentsDescribe, {})),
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
