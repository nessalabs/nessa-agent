import {
  ChannelCreationError,
  type ChannelSource,
  type OwnerPeople,
} from "../../application/ports"
import {
  channelName,
  type ChannelDraft,
  type ChannelFailure,
  type OwnerOption,
} from "../../model/channel-draft"
import type { ProjectBranches } from "../../model/chat-base"
import type { StepAgent } from "../../model/step-agents"
import type { Channel } from "../../model/workspace-index"

export interface InMemoryChannels extends ChannelSource {
  readonly calls: readonly { readonly requestId: string; readonly draft: ChannelDraft }[]
  refuse(failure: ChannelFailure): void
}

export function inMemoryChannels({
  add,
  icons = {},
  suggested = [],
  branches = {},
  owners,
}: {
  add: (channel: Omit<Channel, "sectionId">) => Channel
  icons?: Readonly<Record<string, string>>
  suggested?: readonly StepAgent[]
  branches?: Readonly<Record<string, ProjectBranches>>
  owners?: { readonly choices: readonly OwnerOption[]; readonly reached: OwnerPeople }
}): InMemoryChannels {
  const calls: { requestId: string; draft: ChannelDraft }[] = []
  const made = new Map<string, Channel>()
  let refusal: ChannelFailure | null = null
  const steps = new Map<string, readonly StepAgent[]>()
  const changed = (
    channelId: string,
    change: (held: Channel) => Partial<Channel> | undefined,
  ): Promise<Channel> => {
    for (const [requestId, channel] of made) {
      const next = channel.id === channelId ? change(channel) : undefined
      if (!next) continue
      const kept: Channel = { ...channel, ...next }
      made.set(requestId, kept)
      return Promise.resolve(kept)
    }
    return Promise.reject(new ChannelCreationError("not_allowed"))
  }
  return {
    calls,
    refuse(failure) {
      refusal = failure
    },
    readIcon(channelId) {
      return Promise.resolve(
        Object.hasOwn(icons, channelId) ? (icons[channelId] ?? null) : null,
      )
    },
    branches(channelId) {
      return Promise.resolve(
        Object.hasOwn(branches, channelId) ? (branches[channelId] ?? null) : null,
      )
    },
    create(draft, requestId) {
      calls.push({ requestId, draft })
      const held = made.get(requestId)
      if (held) return Promise.resolve(held)
      const name = channelName(draft.name)
      if (refusal || name === null) {
        const failure = refusal ?? "invalid"
        refusal = null
        return Promise.reject(new ChannelCreationError(failure))
      }
      const id = `sample-channel-${made.size + 1}`
      const main = `sample-coordinator-${made.size + 1}`
      const channel = add({
        id,
        name,
        private: false,
        topic: "",
        folder: draft.folder ?? `~/.nessa/channels/${id}`,
        defaults: { model: draft.model, access: draft.access },
        coordinatorConversationId: main,
        coordinatorOn: draft.coordinator,
        ownBranches: true,
      })
      made.set(requestId, channel)
      return Promise.resolve(channel)
    },
    ...(owners && {
      ownerChoices: () => Promise.resolve(owners.choices),
      ownerPeople: () => Promise.resolve(owners.reached),
    }),
    stepAgents(channelId) {
      return Promise.resolve(steps.get(channelId) ?? suggested)
    },
    setStepAgents(channelId, change) {
      const picked = (steps.get(channelId) ?? suggested).map((agent) => {
        if (!change.steps.includes(agent.step)) return agent
        const { step, suggested: usual } = agent
        const used = change.pick ?? usual
        return {
          step,
          ...(usual && { suggested: usual }),
          ...(change.pick && { picked: change.pick }),
          ...(used && { used }),
        }
      })
      steps.set(channelId, picked)
      return Promise.resolve(picked)
    },
    setDefaults: (channelId, model) =>
      changed(channelId, ({ defaults }) =>
        defaults ? { defaults: { ...defaults, model } } : undefined,
      ),
    setOwnBranches: (channelId, ownBranches) =>
      changed(channelId, () => ({ ownBranches })),
  }
}
