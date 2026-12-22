import type { DecisionSettings, ReplyStyleChoice, ReplyStyles } from "@nessa/client"
import type { GatewayRegistryPort } from "../../workspace"
import { readsFrom } from "../../workspace/model/gateway-id"
import type {
  EnvironmentList,
  EnvironmentSettings,
} from "../application/environment-settings"
import type { DecisionSettingsGateway } from "./decision-settings-gateway"
import type { ReplyStyleGateway } from "./reply-style-gateway"

export interface NessaReplyStyles {
  readonly coordinator: ReplyStyleChoice
  readonly thread: ReplyStyleChoice
}

export function registryEnvironments(registry: GatewayRegistryPort): EnvironmentList {
  return {
    list() {
      const organizations = new Set(
        registry.organizations?.().map((each) => each.gatewayId) ?? [],
      )
      return registry.list().map((gateway) => ({
        id: gateway.gatewayId,
        name: gateway.label,
        online: readsFrom(gateway),
        keepsPeople: gateway.isLocal || organizations.has(gateway.gatewayId),
      }))
    },
    subscribe(listener) {
      return registry.subscribe(() => listener())
    },
  }
}

export function decisionEnvironments(
  gatewayOf: (id: string) => DecisionSettingsGateway,
): EnvironmentSettings<DecisionSettings> {
  return {
    read: async (id) => gatewayOf(id).read(),
    async change(id, patch) {
      const gateway = gatewayOf(id)
      return gateway.set({ ...(await gateway.read()), ...patch })
    },
  }
}

const nessaLevel = ({ nessa }: ReplyStyles): NessaReplyStyles => ({
  coordinator: nessa.coordinator ?? { mode: "plain" },
  thread: nessa.thread ?? { mode: "plain" },
})

export function replyEnvironments(
  gatewayOf: (id: string) => ReplyStyleGateway,
): EnvironmentSettings<NessaReplyStyles> {
  return {
    read: async (id) => nessaLevel(await gatewayOf(id).read()),
    async change(id, patch) {
      const gateway = gatewayOf(id)
      if (patch.coordinator) await gateway.set("coordinator", patch.coordinator)
      if (patch.thread) await gateway.set("thread", patch.thread)
      return nessaLevel(await gateway.read())
    },
  }
}
