import { LOCAL_GATEWAY_ID, parseQualifiedId, qualifyEntityId } from "./gateway-id"
import type { Channel, SessionSummary } from "./workspace-index"

export interface JoinContext {
  readonly localIdentity: string | undefined
  readonly boxGateways: ReadonlyMap<string, string>
}

export interface Joined {
  readonly channels: readonly Channel[]
  readonly sessions: readonly SessionSummary[]
  readonly roots: ReadonlyMap<string, string>
  readonly chatIn: ReadonlyMap<string, string>
  readonly copies: ReadonlySet<string>
}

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
    for (const twin of twinsOf.get(channel.id) ?? [])
      on[parseQualifiedId(twin.id).gatewayId] ??= twin.id
    const folders: Record<string, string> = {}
    for (const { id, folder } of twinsOf.get(channel.id) ?? []) {
      const { gatewayId } = parseQualifiedId(id)
      if (folder !== undefined && on[gatewayId] === id) folders[gatewayId] = folder
    }
    const homeGateway =
      channel.place.homeBox === null
        ? undefined
        : context.boxGateways.get(channel.place.homeBox)
    const home = (homeGateway !== undefined && on[homeGateway]) || channel.id
    return {
      ...channel,
      places: { home, on, ...(Object.keys(folders).length > 0 ? { folders } : {}) },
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

export function rooted(
  session: SessionSummary,
  roots: ReadonlyMap<string, string>,
): SessionSummary {
  const root = roots.get(session.channelId)
  return root === undefined ? session : { ...session, channelId: root }
}

export function channelOnGateway(
  project: Pick<Channel, "id" | "places">,
  gatewayId: string,
): string | undefined {
  if (project.places) return project.places.on[gatewayId]
  return parseQualifiedId(project.id).gatewayId === gatewayId ? project.id : undefined
}

export interface ProjectPart {
  readonly gatewayId: string
  readonly folder?: string
}

export function partsOf(
  project: Pick<Channel, "id" | "folder" | "places" | "chatFolders">,
): readonly ProjectPart[] {
  const own = parseQualifiedId(project.id).gatewayId
  const folders = project.places?.folders ?? {}
  const others = [
    ...Object.keys(project.places?.on ?? {}),
    ...(project.chatFolders ?? []).map((id) => parseQualifiedId(id).gatewayId),
  ]
  return [...new Set([own, ...others])].map((gatewayId) => {
    const elsewhere = Object.hasOwn(folders, gatewayId) ? folders[gatewayId] : undefined
    const folder = gatewayId === own ? project.folder : elsewhere
    return { gatewayId, ...(folder === undefined ? {} : { folder }) }
  })
}

export function homeGateway(project: Pick<Channel, "id" | "places">): string {
  return parseQualifiedId(project.places?.home ?? project.id).gatewayId
}
