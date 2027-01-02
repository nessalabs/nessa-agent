import type {
  ReplyStyleChoice,
  ReplyStyles,
  ToolWay,
  ToolWaysInUse,
  WorktreeSettings,
} from "@nessa/client/internal"
import type { GatewayRegistryPort } from "../../workspace"
import type { ToolChoices } from "../../tools/application/tool-choices"
import { toolIds } from "../../tools/model/tools"
import { readsFrom } from "../../workspace/model/gateway-id"
import {
  createEnvironmentValues,
  keptOnce,
  type EnvironmentList,
  type EnvironmentSettings,
  type EnvironmentValues,
} from "../application/environment-settings"
import type {
  DecisionSettingsGateway,
  EasyChoiceSettings,
} from "./decision-settings-gateway"
import { nessaChoice, type ReplyStyleGateway } from "./reply-style-gateway"
import type { WorktreeSettingsGateway } from "./worktree-settings-gateway"

export interface NessaReplyStyles {
  readonly coordinator: ReplyStyleChoice
  readonly session: ReplyStyleChoice
}

export function registryEnvironments(registry: GatewayRegistryPort): EnvironmentList {
  return {
    list() {
      return registry.list().map((gateway) => ({
        id: gateway.gatewayId,
        name: gateway.label,
        online: readsFrom(gateway),
        ...(gateway.isOrganization ? { isOrganization: true } : {}),
      }))
    },
    subscribe(listener) {
      return registry.subscribe(() => listener())
    },
  }
}

export function decisionEnvironments(
  gatewayOf: (id: string) => DecisionSettingsGateway,
): EnvironmentSettings<EasyChoiceSettings> {
  return {
    read: async (id) => gatewayOf(id).read(),
    async change(id, patch) {
      const gateway = gatewayOf(id)
      return gateway.set({ ...(await gateway.read()), ...patch })
    },
  }
}

const nessaLevel = ({ nessa }: ReplyStyles): NessaReplyStyles => ({
  coordinator: nessaChoice(nessa, "coordinator"),
  session: nessaChoice(nessa, "session"),
})

export function replyEnvironments(
  gatewayOf: (id: string) => ReplyStyleGateway,
): EnvironmentSettings<NessaReplyStyles> {
  return {
    read: async (id) => nessaLevel(await gatewayOf(id).read()),
    async change(id, patch) {
      const gateway = gatewayOf(id)
      if (patch.coordinator) await gateway.set("coordinator", patch.coordinator)
      if (patch.session) await gateway.set("session", patch.session)
      return nessaLevel(await gateway.read())
    },
  }
}

export function worktreeEnvironments(
  gatewayOf: (id: string) => WorktreeSettingsGateway,
): EnvironmentSettings<WorktreeSettings> {
  return {
    read: async (id) => gatewayOf(id).read(),
    change: async (id, patch) => gatewayOf(id).set(patch),
  }
}

export type ToolValues = ToolWaysInUse & { readonly suggestions: boolean }

export function toolEnvironments(choices: ToolChoices): EnvironmentSettings<ToolValues> {
  const read = async (id: string): Promise<ToolValues> => {
    const { effective, suggestions } = await choices.at(id).read()
    return { ...effective, suggestions }
  }
  return {
    read,
    async change(id, { suggestions, ...ways }) {
      for (const tool of toolIds) {
        const way: ToolWay | undefined = ways[tool]
        if (way !== undefined) await choices.at(id).choose(tool, way)
      }
      if (suggestions !== undefined) await choices.letSuggest(id, suggestions)
      return read(id)
    },
  }
}

export function ownEnvironments(environments: EnvironmentList): EnvironmentList {
  return {
    list: () => environments.list().filter((each) => !each.isOrganization),
    subscribe: (listener) => environments.subscribe(listener),
  }
}

export interface EnvironmentChatSettings {
  decisions(): EnvironmentValues<EasyChoiceSettings>
  replies(): EnvironmentValues<NessaReplyStyles>
  worktrees(): EnvironmentValues<WorktreeSettings>
  tools?(): EnvironmentValues<ToolValues>
}

export function environmentChatSettings(
  environments: EnvironmentList,
  gatewaysOf: (id: string) => {
    readonly decisionSettings: DecisionSettingsGateway
    readonly replyStyle: ReplyStyleGateway
    readonly worktreeSettings: WorktreeSettingsGateway
  },
  tools?: ToolChoices,
): EnvironmentChatSettings {
  return {
    ...(tools && {
      tools: keptOnce(() =>
        createEnvironmentValues({ settings: toolEnvironments(tools), environments }),
      ),
    }),
    decisions: keptOnce(() =>
      createEnvironmentValues({
        settings: decisionEnvironments((id) => gatewaysOf(id).decisionSettings),
        environments,
      }),
    ),
    replies: keptOnce(() =>
      createEnvironmentValues({
        settings: replyEnvironments((id) => gatewaysOf(id).replyStyle),
        environments,
      }),
    ),
    worktrees: keptOnce(() =>
      createEnvironmentValues({
        settings: worktreeEnvironments((id) => gatewaysOf(id).worktreeSettings),
        environments: ownEnvironments(environments),
      }),
    ),
  }
}
