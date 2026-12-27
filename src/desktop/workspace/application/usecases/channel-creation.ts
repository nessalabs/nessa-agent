import {
  channelName,
  emptyDraft,
  withResources,
  type ChannelDraft,
  type ChannelFailure,
  type OwnerOption,
  type ResourceKind,
} from "../../model/channel-draft"
import type { Channel, ModelRef } from "../../model/workspace-index"
import { channelOf, type ChannelCreation, type WorkspaceState } from "../workspace-state"
import { navigated, openChannel } from "./navigation"

function editable(state: WorkspaceState, opening: string): ChannelCreation | null {
  const flow = state.channelCreation
  return flow && flow.opening === opening && !flow.creating ? flow : null
}

export function channelCreationOpened(
  state: WorkspaceState,
  { opening, model, gatewayId }: { opening: string; model: ModelRef; gatewayId?: string },
): WorkspaceState {
  if (!state.channelMaking.creatable) return state
  const base = emptyDraft(model)
  return {
    ...state,
    content: "panes",
    channelCreation: {
      opening,
      draft: gatewayId ? { ...base, gatewayId } : base,
      requestId: null,
      creating: false,
      failure: null,
      leftOut: 0,
      kinds: {},
      landing: [],
      owners: [],
    },
  }
}

export function channelOwnersRead(
  state: WorkspaceState,
  { opening, owners }: { opening: string; owners: readonly OwnerOption[] },
): WorkspaceState {
  const flow = state.channelCreation
  if (!flow || flow.opening !== opening) return state
  return { ...state, channelCreation: { ...flow, owners } }
}

export function channelCreationClosed(
  state: WorkspaceState,
  { opening }: { opening: string },
): WorkspaceState {
  return state.channelCreation?.opening === opening
    ? { ...state, channelCreation: null }
    : state
}

export function channelDrafted(
  state: WorkspaceState,
  {
    opening,
    change,
  }: { opening: string; change: Partial<Omit<ChannelDraft, "resources">> },
): WorkspaceState {
  const flow = editable(state, opening)
  if (!flow) return state
  return {
    ...state,
    channelCreation: {
      ...flow,
      draft: { ...flow.draft, ...change },
      requestId: null,
      failure: null,
    },
  }
}

export function channelResourcesAdded(
  state: WorkspaceState,
  {
    opening,
    added,
  }: {
    opening: string
    added: readonly { readonly path: string; readonly kind: ResourceKind }[]
  },
): WorkspaceState {
  const flow = editable(state, opening)
  if (!flow || added.length === 0) return state
  const { resources, leftOut } = withResources(
    flow.draft.resources,
    added.map(({ path }) => path),
  )
  const kinds = { ...flow.kinds }
  for (const { path, kind } of added)
    if (resources.includes(path) && !Object.hasOwn(kinds, path)) kinds[path] = kind
  return {
    ...state,
    channelCreation: {
      ...flow,
      draft: { ...flow.draft, resources },
      requestId: null,
      failure: null,
      leftOut,
      kinds,
    },
  }
}

export function channelDropLanded(
  state: WorkspaceState,
  { opening, drop }: { opening: string; drop: string },
): WorkspaceState {
  const flow = editable(state, opening)
  if (!flow || flow.landing.includes(drop)) return state
  return {
    ...state,
    channelCreation: { ...flow, landing: [...flow.landing, drop] },
  }
}

export function channelDropSettled(
  state: WorkspaceState,
  {
    drop,
    added,
    unread,
  }: {
    drop: string
    added: readonly { readonly path: string; readonly kind: ResourceKind }[]
    unread: number
  },
): WorkspaceState {
  const flow = state.channelCreation
  if (!flow || !flow.landing.includes(drop)) return state
  const settled: WorkspaceState = {
    ...state,
    channelCreation: {
      ...flow,
      landing: flow.landing.filter((each) => each !== drop),
    },
  }
  const kept = channelResourcesAdded(settled, { opening: flow.opening, added })
  const now = kept.channelCreation
  return unread > 0 && now
    ? {
        ...kept,
        channelCreation: {
          ...now,
          leftOut: (added.length > 0 ? now.leftOut : 0) + unread,
        },
      }
    : kept
}

export function channelResourceRemoved(
  state: WorkspaceState,
  { opening, path }: { opening: string; path: string },
): WorkspaceState {
  const flow = editable(state, opening)
  if (!flow || !flow.draft.resources.includes(path)) return state
  return {
    ...state,
    channelCreation: {
      ...flow,
      draft: {
        ...flow.draft,
        resources: flow.draft.resources.filter((resource) => resource !== path),
      },
      requestId: null,
      failure: null,
      leftOut: 0,
    },
  }
}

export function channelCreating(
  state: WorkspaceState,
  { opening, requestId }: { opening: string; requestId: string },
): WorkspaceState {
  const flow = editable(state, opening)
  if (!flow || channelName(flow.draft.name) === null) return state
  return {
    ...state,
    channelCreation: { ...flow, requestId, creating: true, failure: null },
  }
}

export function channelCreationFailed(
  state: WorkspaceState,
  { opening, failure }: { opening: string; failure: ChannelFailure },
): WorkspaceState {
  const flow = state.channelCreation
  if (!flow || flow.opening !== opening || !flow.creating) return state
  return { ...state, channelCreation: { ...flow, creating: false, failure } }
}

export function channelMade(
  state: WorkspaceState,
  { opening, channel, draftId }: { opening: string; channel: Channel; draftId: string },
): WorkspaceState {
  const listed = channelOf(state, channel.id)
    ? state
    : { ...state, channels: [...state.channels, channel] }
  const flow = state.channelCreation
  if (!flow || flow.opening !== opening) return listed
  return navigated(
    openChannel({ ...listed, channelCreation: null }, { channelId: channel.id, draftId }),
  )
}
