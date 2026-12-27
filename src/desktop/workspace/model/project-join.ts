import { LOCAL_GATEWAY_ID, parseQualifiedId, qualifyEntityId } from "./gateway-id"
import type { Channel, SessionSummary } from "./workspace-index"

/** What the window knows of the gateways when it joins a project's channels. */
export interface JoinContext {
  /** The Mac gateway's own identity, once its handshake said it. */
  readonly localIdentity: string | undefined
  /** The registry gateway id of each box the window has an entry for, by box id. */
  readonly boxGateways: ReadonlyMap<string, string>
}

export interface Joined {
  readonly channels: readonly Channel[]
  readonly sessions: readonly SessionSummary[]
  /** Each twin's index id, to its root's: for sessions that arrive later. */
  readonly roots: ReadonlyMap<string, string>
  readonly chatIn: ReadonlyMap<string, string>
  readonly copies: ReadonlySet<string>
}

/**
 * One project, wherever its sessions run. A channel on a box that says it is
 * the twin of a root on this Mac is not listed; its sessions are listed under
 * the root. The root gets `places`: its channel on each gateway and the one
 * new sessions start in. A twin whose root is not this Mac's stays a channel
 * of its own. A twin is the home even while its box is asleep or not read
 * yet: a new session wakes the box rather than starting on the Mac. Only a
 * box this window has no entry for at all leaves the root as the home.
 */
export function joinProjects(
  channels: readonly Channel[],
  sessions: readonly SessionSummary[],
  context: JoinContext,
): Joined {
  const roots = new Map<string, string>()
  const twinsOf = new Map<string, Channel[]>()
  const foldersOf = new Map<string, string[]>()
  const chatIn = new Map<string, string>()
  const kept: Channel[] = []
  const rootIds = new Set(
    channels.filter((channel) => channel.gatewayId === LOCAL_GATEWAY_ID).map((c) => c.id),
  )
  for (const channel of channels) {
    const twinOf = channel.twinOf
    const isOurs =
      twinOf?.gateway === context.localIdentity || context.localIdentity === undefined
    if (twinOf?.chat !== undefined && channel.gatewayId !== LOCAL_GATEWAY_ID && isOurs) {
      chatIn.set(channel.id, twinOf.chat)
      if (!rootIds.has(twinOf.channel)) continue
      roots.set(channel.id, twinOf.channel)
      foldersOf.set(twinOf.channel, [
        ...(foldersOf.get(twinOf.channel) ?? []),
        channel.id,
      ])
      continue
    }
    if (
      twinOf &&
      channel.gatewayId !== LOCAL_GATEWAY_ID &&
      context.localIdentity !== undefined &&
      twinOf.gateway === context.localIdentity &&
      rootIds.has(twinOf.channel)
    ) {
      roots.set(channel.id, twinOf.channel)
      twinsOf.set(twinOf.channel, [...(twinsOf.get(twinOf.channel) ?? []), channel])
      continue
    }
    kept.push(channel)
  }
  const begun = new Set(sessions.map((session) => session.id))
  const joined = kept.map((each) => {
    const chatFolders = foldersOf.get(each.id)
    const channel = chatFolders ? { ...each, chatFolders } : each
    if (channel.gatewayId !== LOCAL_GATEWAY_ID || !channel.place) return channel
    const on: Record<string, string> = { [LOCAL_GATEWAY_ID]: channel.id }
    for (const twin of channel.place.twins) {
      const gatewayId = context.boxGateways.get(twin.box)
      if (gatewayId === undefined) continue
      on[gatewayId] = qualifyEntityId(gatewayId, twin.channel)
    }
    // A twin hidden under this root is always among its places, so the one
    // map of a project's channels (`rootsOf`) holds every twin hidden here.
    for (const twin of twinsOf.get(channel.id) ?? [])
      on[parseQualifiedId(twin.id).gatewayId] ??= twin.id
    const homeGateway =
      channel.place.homeBox === null
        ? undefined
        : context.boxGateways.get(channel.place.homeBox)
    const home = (homeGateway !== undefined && on[homeGateway]) || channel.id
    return {
      ...channel,
      places: { home, on },
      ...projectCoordinator(channel, twinsOf.get(channel.id) ?? [], home, begun),
    }
  })
  return {
    channels: joined,
    sessions: sessions.map((session) => rooted(session, roots)),
    roots,
    chatIn,
    copies: new Set(
      sessions
        .filter(
          ({ id, channelId }) => chatIn.get(channelId) === parseQualifiedId(id).rawId,
        )
        .map((session) => session.id),
    ),
  }
}

function projectCoordinator(
  root: Channel,
  twins: readonly Channel[],
  home: string,
  begun: ReadonlySet<string>,
): Pick<Channel, "coordinatorConversationId"> {
  const own = root.coordinatorConversationId
  if (own === undefined) return {}
  const placed = twins.flatMap((twin) =>
    twin.coordinatorConversationId === undefined ? [] : [twin.coordinatorConversationId],
  )
  const started = [own, ...placed].find((id) => begun.has(id))
  if (started !== undefined) return { coordinatorConversationId: started }
  const homeGatewayId = parseQualifiedId(home).gatewayId
  const onHome =
    home === root.id
      ? own
      : (twins.find((twin) => twin.id === home)?.coordinatorConversationId ??
        qualifyEntityId(homeGatewayId, parseQualifiedId(own).rawId))
  return { coordinatorConversationId: onHome }
}

const rootsByChannels = new WeakMap<readonly Channel[], ReadonlyMap<string, string>>()

/**
 * Each twin's index id, to its root's, as the listed roots' places say. The
 * window's channels are the one record of which channel is a project's
 * twin, so a session is filed under its project by the same rule whichever
 * path brought it and whenever the twin became known.
 */
export function rootsOf(channels: readonly Channel[]): ReadonlyMap<string, string> {
  const held = rootsByChannels.get(channels)
  if (held) return held
  const roots = new Map<string, string>()
  for (const channel of channels)
    for (const id of [
      ...Object.values(channel.places?.on ?? {}),
      ...(channel.chatFolders ?? []),
    ])
      if (id !== channel.id) roots.set(id, channel.id)
  rootsByChannels.set(channels, roots)
  return roots
}

/** A session in a twin, listed under its root. */
export function rooted(
  session: SessionSummary,
  roots: ReadonlyMap<string, string>,
): SessionSummary {
  const root = roots.get(session.channelId)
  return root === undefined ? session : { ...session, channelId: root }
}

/**
 * The channel a new session in `project` starts in on `gatewayId`: the
 * project's own channel there. None when the project has none there.
 */
export function channelOnGateway(
  project: Pick<Channel, "id" | "places">,
  gatewayId: string,
): string | undefined {
  if (project.places) return project.places.on[gatewayId]
  return parseQualifiedId(project.id).gatewayId === gatewayId ? project.id : undefined
}

/** The gateway a new session in `project` starts on. */
export function homeGateway(project: Pick<Channel, "id" | "places">): string {
  return parseQualifiedId(project.places?.home ?? project.id).gatewayId
}
