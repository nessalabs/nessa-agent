/**
 * Switching where a project runs (docs/state/services/desktop/workspace/
 * project-place.md). The reducer (`model/project-place.ts`) decides; this
 * runs the step it asks for and hands back the answer with the version of
 * the pick that asked. The gateways own every lasting fact: the box, the
 * twin, and the root's home. Each step asks them again rather than keeping
 * an answer here, which is safe because every one of them is idempotent.
 */
import { channelRules } from "@nessa/client/internal"
import { ChannelCreationError, type ChannelSource } from "../../application/ports"
import { channelOf, gatewayStartsOn } from "../../application/workspace-state"
import type { Channel } from "../../model/workspace-index"
import { homeGateway } from "../../model/project-join"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../model/gateway-id"
import {
  placeTransition,
  settledPlace,
  workingElsewhere,
  type Place,
  type PlaceEffect,
  type PlaceEvent,
  type PlaceFailure,
  type PlaceSwitch,
} from "../../model/project-place"
import { cloudBoxRefusalWords } from "../../model/cloud-box"
import { loadWorkspace, type WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { placeChanged } = workspaceActions

/**
 * Where a project's new sessions start now, as the window last read it: the
 * gateway its new sessions are routed to (`homeGateway`). The tick and the
 * routing read this one fact, so they can never say different places.
 */
export function placeOf(
  state: { readonly channels: readonly Channel[] },
  channelId: string,
): Place {
  const channel = state.channels.find((each) => each.id === channelId)
  return channel && homeGateway(channel) !== LOCAL_GATEWAY_ID ? "cloud" : "here"
}

function switchOf(
  state: { readonly places: Readonly<Record<string, PlaceSwitch>> },
  channelId: string,
): PlaceSwitch {
  return state.places[channelId] ?? settledPlace
}

/** Applies one event to the project's switch and runs the step it asks for. */
function placeEvent(channelId: string, event: PlaceEvent): WorkspaceCommand {
  return (dispatch, getState) => {
    const next = placeTransition(switchOf(getState().workspace, channelId), event)
    dispatch(placeChanged({ channelId, place: next.state }))
    if (next.effect) void dispatch(runStep(channelId, next.effect))
  }
}

/** The name the window gives a gateway where sessions run. */
function placeName(state: { gateways: Readonly<Record<string, { label: string }>> }) {
  return (gatewayId: string) =>
    gatewayId === LOCAL_GATEWAY_ID
      ? (state.gateways[LOCAL_GATEWAY_ID]?.label ?? "This Mac")
      : "your cloud box"
}

/**
 * The person picks where a project runs. The place it already runs in lets
 * any switch go; another one asks first when sessions work elsewhere.
 */
export function pickPlace({
  channelId,
  to,
}: {
  channelId: string
  to: Place
}): WorkspaceCommand {
  return (dispatch, getState) => {
    const state = getState().workspace
    const home = placeOf(state, channelId)
    const working =
      to === home
        ? []
        : workingElsewhere(Object.values(state.sessions), channelId, to, placeName(state))
    dispatch(placeEvent(channelId, { kind: "pick", target: to, home, working }))
  }
}

/** Switch after all, from the dialog that said what stays where it is. */
export function confirmPlace(channelId: string): WorkspaceCommand {
  return (dispatch) => dispatch(placeEvent(channelId, { kind: "confirm" }))
}

export function cancelPlace(channelId: string): WorkspaceCommand {
  return (dispatch) => dispatch(placeEvent(channelId, { kind: "cancel" }))
}

export function retryPlace(channelId: string): WorkspaceCommand {
  return (dispatch) => dispatch(placeEvent(channelId, { kind: "retry" }))
}

const refused = (error: unknown): PlaceFailure | undefined =>
  error instanceof ChannelCreationError
    ? error.reason === "place-changed"
      ? "changed"
      : error.reason === "box-not-found" || error.reason === "not_allowed"
        ? "refused"
        : undefined
    : undefined

const notConnected = {
  failed: "signIn",
  locked: "locked",
  "not-connected": "notConnected",
} as const satisfies Record<string, PlaceFailure>

/** Runs one step of a switch and hands its answer back to the reducer. */
function runStep(
  channelId: string,
  effect: PlaceEffect,
): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { cloudPlaces, channels, newId }) => {
    const { v, step, target } = effect
    if (step === "commit") {
      let outcome: "ok" | "changed" | "refused" | "lost"
      try {
        const root = channelOf(getState().workspace, channelId)
        if (!root || !channels?.setHome) throw new ChannelCreationError("unavailable")
        const version = root.place?.revision ?? 0
        let home: { box: string; channel: string } | null = null
        if (target === "cloud") {
          if (!cloudPlaces || !effect.cloud) throw new ChannelCreationError("unavailable")
          const box = await cloudPlaces.box(effect.cloud)
          home = {
            box: box.boxId,
            channel: parseQualifiedId(await twinOn(box.gatewayId)).rawId,
          }
        }
        await channels.setHome(channelId, version, home, newId())
        outcome = "ok"
      } catch (error) {
        const failure = refused(error)
        outcome =
          failure === "changed" ? "changed" : failure === "refused" ? "refused" : "lost"
      }
      // The root as the gateway has it now, whatever the answer said.
      await dispatch(loadWorkspace())
      // Settled only once the gateway said yes and the window's copy, which
      // routes new sessions, says so too. A yes the read has not brought in
      // yet is unconfirmed: the switch stays open and Try again reads again.
      const confirmed =
        outcome === "ok" && placeOf(getState().workspace, channelId) === target
      dispatch(
        placeEvent(channelId, {
          kind: "committed",
          v,
          outcome: outcome === "ok" && !confirmed ? "lost" : outcome,
          home: confirmed ? target : undefined,
        }),
      )
      return
    }
    let asked = effect.cloud
    try {
      if (!cloudPlaces) throw new ChannelCreationError("unavailable")
      if (step === "signIn") {
        const cloud = await cloudPlaces.chosen()
        asked = cloud
        const wanted = () => {
          const now = getState().workspace.places[channelId]
          return now?.phase === "moving" && now.v === v
        }
        if (!wanted()) return
        const answer = await cloudPlaces.connect(cloud, wanted)
        dispatch(
          placeEvent(
            channelId,
            answer === "connected"
              ? { kind: "done", v, step, cloud }
              : { kind: "failed", v, step, cloud, cause: notConnected[answer] },
          ),
        )
        return
      }
      if (!effect.cloud) throw new ChannelCreationError("unavailable")
      const box = await cloudPlaces.box(effect.cloud)
      if (step === "reach") await cloudPlaces.reach(box.gatewayId)
      else if (step === "twin") await twinOn(box.gatewayId)
      dispatch(placeEvent(channelId, { kind: "done", v, step }))
    } catch (error) {
      console.error(`Switching where a project runs failed at ${step}`, error)
      const cause: PlaceFailure =
        step === "box"
          ? "box"
          : step === "reach"
            ? "unreachable"
            : step === "twin"
              ? error instanceof ChannelCreationError &&
                error.reason === "folder-too-large"
                ? "tooLarge"
                : "twin"
              : "cloud"
      const said =
        step === "box" || step === "reach" ? cloudBoxRefusalWords(error) : undefined
      dispatch(
        placeEvent(channelId, { kind: "failed", v, step, cause, cloud: asked, said }),
      )
    }

    async function twinOn(gatewayId: string): Promise<string> {
      const root = channelOf(getState().workspace, channelId)
      if (!root || !channels || !cloudPlaces)
        throw new ChannelCreationError("unavailable")
      const identity = await cloudPlaces.identity()
      const model =
        root.defaults?.model ?? gatewayStartsOn(getState().workspace, gatewayId)
      if (!model) throw new ChannelCreationError("invalid")
      const twin = await channels.create(
        {
          name: root.name,
          folder: null,
          model,
          access: root.defaults?.access ?? root.access ?? "ask",
          coordinator: false,
          notes: root.notes ?? "",
          resources: [],
          gatewayId,
          twinOf: {
            gateway: identity,
            channel: channelId,
            ...(root.coordinatorConversationId === undefined
              ? {}
              : {
                  coordinator: parseQualifiedId(root.coordinatorConversationId).rawId,
                }),
          },
        },
        `home-${identity}-${channelId}`,
      )
      await copyFolder(channels, channelId, twin.id, newId)
      return twin.id
    }
  }
}

export async function copyFolder(
  channels: ChannelSource,
  rootId: string,
  twinId: string,
  newId: () => string,
): Promise<void> {
  const { packFolder, readPack, seedFolder } = channels
  if (!packFolder || !readPack || !seedFolder)
    throw new ChannelCreationError("unavailable")
  const asked = await seedFolder.call(
    channels,
    twinId,
    { size: 1, digest: NO_PACK, offset: 0, data: new Uint8Array() },
    newId(),
  )
  if (asked.seeded) return
  const pack = await packFolder.call(channels, rootId, newId())
  let offset = 0
  for (
    let pieces = 0;
    pieces <= Math.ceil(pack.size / PIECE) + MAX_RESTARTS;
    pieces += 1
  ) {
    const data = await readPack.call(channels, rootId, pack.digest, offset)
    const answer = await seedFolder.call(
      channels,
      twinId,
      { ...pack, offset, data },
      newId(),
    )
    if (answer.seeded) return
    if (answer.received === offset && data.length === 0)
      throw new ChannelCreationError("copy-lost")
    offset = answer.received
  }
  throw new ChannelCreationError("copy-lost")
}

const PIECE = channelRules.copyChunkBytes
const NO_PACK = `sha256:${"0".repeat(64)}`
const MAX_RESTARTS = 2
