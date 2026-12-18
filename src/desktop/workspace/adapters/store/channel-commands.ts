/**
 * The "New channel" flow's commands, re-exported by `commands.ts`, the one
 * list. The flow's rules are `usecases/channel-creation.ts`; these add what
 * it needs from outside: a fresh id, the system's pickers, and the source.
 * Each acts in the flow open now, by its opening, so an answer that comes
 * after it closed changes nothing. An agent drives it as a person does:
 *
 * ```ts
 * store.dispatch(openChannelCreation())
 * store.dispatch(draftChannel({ change: { name: "Design review" } }))
 * store.dispatch(answerChannelStep())
 * await store.dispatch(createChannel())
 * ```
 */
import {
  ChannelCreationError,
  channelFailure,
  type OwnerPeople,
} from "../../application/ports"
import {
  canCreate,
  type ChannelDraft,
  type ChannelStep,
  type OwnerOption,
} from "../../model/channel-draft"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import type { ChannelOwner } from "../../model/workspace-index"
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
  channelStepAsked,
  channelStepAnswered,
  channelCreating,
  channelCreationFailed,
  channelMade,
  channelHomeKnown,
  channelPlaced,
} = workspaceActions

/** The flow's opening, when one is open. */
const openingOf = (state: {
  workspace: { channelCreation: { opening: string } | null }
}) => state.workspace.channelCreation?.opening

/**
 * Opens the flow, starting on the model a new channel on the gateway
 * starts on (`gatewayStartsOn`); nothing opens with no model to start on,
 * as while the window holds none of that gateway's channels. Where the window has pickers, the person's home
 * folder is asked for once, so the paths they pick read from `~`.
 */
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

/**
 * Asks the flow's gateway who the new channel may be given to, once for the
 * opening now. With more than one owner the flow asks who should own it;
 * with no answer it asks nothing and the channel is the person's own. Only
 * a window that shows teams asks (`teams` feature).
 */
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

/** Who the person may give work on `gatewayId` to, as the gateway answers now. */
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

/** Who reaches work `owner` owns on `gatewayId`, the person first. */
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

/**
 * Gives a made channel to `to`. The gateway decides; a refusal throws its
 * `ChannelCreationError`. Moved, the index is read again, so every list
 * shows the owner the gateway now holds.
 */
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

/** Closes the flow (Esc, or its close button). */
export function closeChannelCreation(): WorkspaceCommand {
  return (dispatch, getState) => {
    const opening = openingOf(getState())
    if (opening) dispatch(channelCreationClosed({ opening }))
  }
}

/** Changes the draft: its name, folder, model, access or notes. */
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

/** Asks a step again: an answered line clicked. */
export function askChannelStep({ step }: { step: ChannelStep }): WorkspaceCommand {
  return (dispatch, getState) => {
    const opening = openingOf(getState())
    if (opening) dispatch(channelStepAsked({ opening, step }))
  }
}

/** Answers the step being asked and goes on to the next. */
export function answerChannelStep(): WorkspaceCommand {
  return (dispatch, getState) => {
    const opening = openingOf(getState())
    if (opening) dispatch(channelStepAnswered({ opening }))
  }
}

/** Takes one file or folder off the channel. */
export function removeChannelResource({ path }: { path: string }): WorkspaceCommand {
  return (dispatch, getState) => {
    const opening = openingOf(getState())
    if (opening) dispatch(channelResourceRemoved({ opening, path }))
  }
}

/** Asks the system's picker for the channel's folder; cancelled, nothing changes. */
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

/** Asks the system's picker for files, or folders, to attach; cancelled, nothing changes. */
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

/**
 * Watches for files and folders dragged onto the window while the flow is
 * open: `dragging` says when a drag is over it, and what is dropped on the
 * files question is added as a pick's answer is. The host names a drop as it
 * lands and answers with its paths only after looking at them, which can be
 * seconds later, so the flow keeps each landed name (`landing`) and Create
 * waits for it. A drop that landed while the flow asked something else,
 * whose flow has since closed (even if another has opened), or whose paths
 * come once the question has moved on, adds nothing. Answers how to stop
 * watching; where the window is never told of a drop, it watches nothing.
 */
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

/**
 * Turns a made channel's coordinator on or off, from its settings. The index
 * takes the answer at once and is read again so every list agrees. Answers
 * whether it was changed; a refusal throws its `ChannelCreationError`.
 */
export function setChannelCoordinator({
  channelId,
  on,
}: {
  channelId: string
  on: boolean
}): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, _getState, { channels, newId }) => {
    if (!channels?.setCoordinator) return false
    const channel = await channels.setCoordinator(channelId, on, newId())
    dispatch(channelPlaced({ channel }))
    void dispatch(loadWorkspace())
    return true
  }
}

/**
 * Makes the channel from the draft as the store holds it now. Made, it joins
 * the index and opens, and the index is read again so the source lists it
 * too. Refused, the flow says why at the step it is about. With a drop still
 * landing it makes nothing: the draft is not yet what the person gave it.
 * Returns the channel's id, or nothing.
 */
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

/** The project's icon as its gateway finds it, or null when it has none. */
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
