import {
  ChannelCreationError,
  channelFailure,
  type OwnerPeople,
} from "../../application/ports"
import { canCreate, type ChannelDraft, type OwnerOption } from "../../model/channel-draft"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import type { StepAgent, StepChange } from "../../model/step-agents"
import type { ChannelOwner, ModelRef } from "../../model/workspace-index"
import { gatewayStartsOn } from "../../application/workspace-state"
import { loadWorkspace, type WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const {
  channelCreationOpened,
  channelCreationClosed,
  channelOwnersRead,
  channelDrafted,
  channelResourcesAdded,
  channelResourceRemoved,
  channelDropLanded,
  channelDropSettled,
  channelCreating,
  channelCreationFailed,
  channelMade,
  channelHomeKnown,
  channelPlaced,
} = workspaceActions

const openingOf = (state: {
  workspace: { channelCreation: { opening: string } | null }
}) => state.workspace.channelCreation?.opening

export function openChannelCreation(gatewayId?: string): WorkspaceCommand {
  return (dispatch, getState, { newId, paths }) => {
    const activeGatewayId = getState().workspace.activeGatewayId
    const targetGatewayId = gatewayId ?? activeGatewayId
    const model = gatewayStartsOn(getState().workspace, targetGatewayId)
    if (!model) return
    dispatch(
      channelCreationOpened({
        opening: newId(),
        model,
        gatewayId:
          gatewayId ??
          (targetGatewayId !== LOCAL_GATEWAY_ID ? targetGatewayId : undefined),
      }),
    )
    if (!paths || getState().workspace.channelMaking.home !== null) return
    void paths.home().then(
      (home) => {
        if (home) dispatch(channelHomeKnown({ home }))
      },
      (error: unknown) => console.warn("The home folder was not read", error),
    )
  }
}

export function readChannelOwners(): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { channels }) => {
    const flow = getState().workspace.channelCreation
    if (!flow || !channels?.ownerChoices) return
    const { opening } = flow
    try {
      const owners = await channels.ownerChoices(
        flow.draft.gatewayId ?? getState().workspace.activeGatewayId,
      )
      dispatch(channelOwnersRead({ opening, owners }))
    } catch (error) {
      console.warn("Who may own a new project was not read", error)
    }
  }
}

export function readOwnerChoices({
  gatewayId,
}: {
  gatewayId: string
}): WorkspaceCommand<Promise<readonly OwnerOption[]>> {
  return async (_dispatch, _getState, { channels }) => {
    if (!channels?.ownerChoices) throw new ChannelCreationError("unavailable")
    return channels.ownerChoices(gatewayId)
  }
}

export function readOwnerPeople({
  gatewayId,
  owner,
}: {
  gatewayId: string
  owner: ChannelOwner
}): WorkspaceCommand<Promise<OwnerPeople>> {
  return async (_dispatch, _getState, { channels }) => {
    if (!channels?.ownerPeople) throw new ChannelCreationError("unavailable")
    return channels.ownerPeople(gatewayId, owner)
  }
}

export function transferChannelOwner({
  channelId,
  to,
}: {
  channelId: string
  to: ChannelOwner
}): WorkspaceCommand<Promise<void>> {
  return async (dispatch, _getState, { channels, newId }) => {
    if (!channels?.transferOwner) throw new ChannelCreationError("unavailable")
    await channels.transferOwner(channelId, to, newId())
    await dispatch(loadWorkspace())
  }
}

export function closeChannelCreation(): WorkspaceCommand {
  return (dispatch, getState) => {
    const opening = openingOf(getState())
    if (opening) dispatch(channelCreationClosed({ opening }))
  }
}

export function draftChannel({
  change,
}: {
  change: Partial<Omit<ChannelDraft, "resources">>
}): WorkspaceCommand {
  return (dispatch, getState) => {
    const opening = openingOf(getState())
    if (opening) dispatch(channelDrafted({ opening, change }))
  }
}

export function removeChannelResource({ path }: { path: string }): WorkspaceCommand {
  return (dispatch, getState) => {
    const opening = openingOf(getState())
    if (opening) dispatch(channelResourceRemoved({ opening, path }))
  }
}

export function chooseChannelFolder(): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { paths }) => {
    const opening = openingOf(getState())
    if (!opening || !paths) return
    const folder = await paths.folder().catch((error: unknown) => {
      console.error("The folder picker failed", error)
      return null
    })
    if (folder !== null) dispatch(channelDrafted({ opening, change: { folder } }))
  }
}

export function addChannelResources({
  kind,
}: {
  kind: "files" | "folders"
}): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { paths }) => {
    const opening = openingOf(getState())
    if (!opening || !paths) return
    const picked = await paths.resources(kind).catch((error: unknown) => {
      console.error("The file picker failed", error)
      return [] as readonly string[]
    })
    const each = kind === "folders" ? "folder" : "file"
    dispatch(
      channelResourcesAdded({
        opening,
        added: picked.map((path) => ({ path, kind: each })),
      }),
    )
  }
}

export function watchChannelDrops({
  dragging,
}: {
  dragging: (over: boolean) => void
}): WorkspaceCommand<() => void> {
  return (dispatch, getState, { paths }) => {
    if (!paths?.drops) return () => {}
    return paths.drops({
      dragging,
      began: (drop) => {
        const opening = openingOf(getState())
        if (opening) dispatch(channelDropLanded({ opening, drop }))
      },
      dropped: (drop, added, unread) =>
        dispatch(channelDropSettled({ drop, added, unread })),
    })
  }
}

export function setChannelDefaults({
  channelId,
  model,
}: {
  channelId: string
  model: ModelRef
}): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, _getState, { channels, newId }) => {
    if (!channels?.setDefaults) return false
    const channel = await channels.setDefaults(channelId, model, newId())
    dispatch(channelPlaced({ channel }))
    void dispatch(loadWorkspace())
    return true
  }
}

export function readStepAgents(
  channelId: string,
): WorkspaceCommand<Promise<readonly StepAgent[]>> {
  return async (_dispatch, _getState, { channels }) => {
    if (!channels?.stepAgents) throw new ChannelCreationError("unavailable")
    return channels.stepAgents(channelId)
  }
}

export function setStepAgents(
  channelId: string,
  change: StepChange,
): WorkspaceCommand<Promise<readonly StepAgent[]>> {
  return async (_dispatch, _getState, { channels, newId }) => {
    if (!channels?.setStepAgents) throw new ChannelCreationError("unavailable")
    return channels.setStepAgents(channelId, change, newId())
  }
}

export function createChannel(): WorkspaceCommand<Promise<string | undefined>> {
  return async (dispatch, getState, { channels, newId }) => {
    const flow = getState().workspace.channelCreation
    if (
      !flow ||
      flow.creating ||
      flow.landing.length > 0 ||
      !channels ||
      !canCreate(flow.draft)
    )
      return undefined
    const { opening, draft } = flow
    const requestId = flow.requestId ?? newId()
    dispatch(channelCreating({ opening, requestId }))
    try {
      const channel = await channels.create(draft, requestId)
      dispatch(channelMade({ opening, channel, draftId: newId() }))
      void dispatch(loadWorkspace())
      return channel.id
    } catch (error) {
      dispatch(channelCreationFailed({ opening, failure: channelFailure(error) }))
      return undefined
    }
  }
}

export function readProjectIcon({
  channelId,
}: {
  channelId: string
}): WorkspaceCommand<Promise<string | null>> {
  return async (_dispatch, _getState, { channels }) => {
    if (!channels?.readIcon) return null
    return channels.readIcon(channelId)
  }
}
