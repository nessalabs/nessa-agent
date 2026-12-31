import { FOLLOW_RETRY_MS, gatewayEffects } from "../conversation/adapters/gateway/effects"
import { gatewayKeptPages } from "../conversation/adapters/gateway/kept-pages"
import { panelPullPlace } from "./pull-place"
import { createPeople, createPullChecks, readPerson } from "../conversation"
import { monotonicElapsed } from "../clock"
import { followAgentChoices } from "../panel/adapters/agent-choices"
import { createAttachmentResources } from "../panel/adapters/attachment-resources"
import { sha256Digest } from "../conversation/adapters/browser/sha256"
import {
  nativeCredentialSource,
  nativeGatewayEndpointSource,
} from "../session/adapters/client/credential-source"
import type { CredentialSource, GatewayEndpointSource } from "@nessa/client/internal"
import { loadEnvironment, type Environment } from "../env/environment"
import { scenarioEffects } from "../conversation/adapters/scenario/effects"
import { monotonicWallClock } from "../conversation/adapters/browser/wall-clock"
import { createSessionHandle, type PanelSession } from "../session/adapters/client/handle"
import {
  connectDevSession,
  type ConnectDevSessionDeps,
} from "../session/adapters/client/dev-session"
import type { ConversationEffects } from "../conversation/application/ports"
import {
  assignedAgentReadiness,
  httpAgentReadiness,
  refreshedAgentReadiness,
} from "../onboarding/adapters/agents"
import { learnAgentsFrom, neverListed } from "../onboarding/adapters/agents"
import { loadAssignedGatewayEndpoint, loadChosenAgent, onSetupRecorded } from "../host"
import type { AgentReadinessSource } from "../onboarding/application/ports"
import { hasNativeHost } from "../host"
import { PreparedOperationTable } from "../conversation/adapters/store/prepared-operation-table"

export function createDependencies(
  options: {
    environment?: Environment
    connectSession?: typeof connectDevSession
    conversation?: ConversationEffects
    agents?: AgentReadinessSource
    credentialSource?: CredentialSource
    endpointSource?: GatewayEndpointSource
    clientConnect?: ConnectDevSessionDeps["connect"]
    clientId?: string
    digest?: (bytes: Blob) => Promise<string>
    canChoosePaths?: boolean
    now?: () => number
  } = {},
) {
  const config = options.environment ?? loadEnvironment({})
  const session = createSessionHandle()
  let chosen: Promise<string | undefined> | undefined
  const ask = (): Promise<string | undefined> => {
    const asking: Promise<string | undefined> = loadChosenAgent()
      .then((answer) => {
        if (answer.outcome !== "chosen" && chosen === asking) chosen = undefined
        return answer.outcome === "chosen" ? answer.agent : undefined
      })
      .catch((cause: unknown) => {
        if (chosen === asking) chosen = undefined
        throw cause
      })
    return asking
  }
  const chosenAgent = () => (chosen ??= ask())
  const recordedListeners = new Set<() => void>()
  void onSetupRecorded(() => {
    chosen = undefined
    for (const listener of recordedListeners) listener()
  })
  const setupRecorded = (listener: () => void) => {
    recordedListeners.add(listener)
    return () => void recordedListeners.delete(listener)
  }
  const now = options.now ?? monotonicWallClock()
  const retryAfter = (ms: number, run: () => void) => {
    const timer = setTimeout(run, ms)
    return () => clearTimeout(timer)
  }
  learnAgentsFrom(
    (listener) => {
      const adopted = () => {
        const client = session.get()
        if (client) listener(client)
      }
      adopted()
      return session.subscribe(adopted)
    },
    neverListed,
    retryAfter,
  )
  const connected = () =>
    new Promise<PanelSession>((resolve) => {
      const adopted = () => {
        const client = session.get()
        if (client) resolve(client)
        return client !== null
      }
      if (adopted()) return
      const stop = session.subscribe(() => {
        if (adopted()) stop()
      })
    })
  const followAgain = () =>
    new Promise<void>((resolve) => setTimeout(resolve, FOLLOW_RETRY_MS))
  return {
    pullChecks: {
      checks: createPullChecks({ elapsed: monotonicElapsed(), after: retryAfter }),
      placeOf: panelPullPlace(() => session.get()),
    },
    people: createPeople(async (address) => readPerson(await connected(), address)),
    keptPages: gatewayKeptPages(() => session.get(), followAgain),
    followConversationChoices: followAgentChoices(
      () => session.get(),
      followAgain,
      chosenAgent,
      setupRecorded,
    ),
    session,
    attachments: createAttachmentResources(),
    rememberChosenAgent: (agent: string) => {
      chosen = Promise.resolve(agent)
    },
    digest: options.digest ?? sha256Digest,
    canChoosePaths: options.canChoosePaths ?? hasNativeHost(),
    now,
    agents:
      options.agents ??
      refreshedAgentReadiness(
        hasNativeHost()
          ? assignedAgentReadiness({
              endpoint: () => loadAssignedGatewayEndpoint(config.stage),
            })
          : httpAgentReadiness({ baseUrl: config.gatewayBaseUrl }),
        () => session.get() ?? undefined,
      ),
    usesLocalSession: config.conversation.backend === "local",
    connectSession:
      options.connectSession ??
      (() =>
        connectDevSession({
          connect: options.clientConnect,
          stage: config.stage,
          gatewayBaseUrl: config.gatewayBaseUrlOverride,
          clientId: options.clientId,
          credentialSource: options.credentialSource ?? nativeCredentialSource(),
          endpointSource: options.endpointSource ?? nativeGatewayEndpointSource(),
        })),
    conversation:
      options.conversation ??
      (config.conversation.backend === "scenario"
        ? scenarioEffects(config.conversation.scenario)
        : gatewayEffects(
            () => session.get(),
            (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
            now,
            chosenAgent,
          )),
  }
}

export function createPreparedOperationTable(): PreparedOperationTable {
  return new PreparedOperationTable()
}
export type AppDependencies = ReturnType<typeof createDependencies>
