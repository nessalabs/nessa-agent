import type {
  ChatPlaces,
  CloudPlaces,
  LinkedFolders,
  WorkspaceSource,
} from "../../application/ports"
import type { ChatPlace } from "../../model/chat-place"
import type { WorkspaceIndex } from "../../model/workspace-index"

export const sampleMovedChat = "split-panes"
const looseChats = "gateway-conversations"
const boxId = "sample-box"

const scenes: Readonly<Record<string, Omit<ChatPlace, "sessionId"> | null>> = {
  home: null,
  going: { work: "going", boxId, trouble: null, told: null },
  there: { work: "there", boxId, trouble: null, told: null },
  loose: { work: "there", boxId, trouble: null, told: null },
  asks: {
    work: "there",
    boxId,
    trouble: null,
    told: null,
    folderAsk: {
      askId: "sample-ask",
      path: "/Users/sam/Movies/Sidebar recordings",
      why: "to see what the flicker looked like before the fix",
    },
  },
  returning: { work: "returning", boxId, trouble: null, told: null },
}

function outsideProjects(index: WorkspaceIndex): WorkspaceIndex {
  const moved = index.sessions.find(({ id }) => id === sampleMovedChat)
  const project = index.channels.find(({ id }) => id === moved?.channelId)
  if (!project) return index
  return {
    ...index,
    channels: [...index.channels, { ...project, id: looseChats, name: "Conversations" }],
    sessions: index.sessions.map((session) =>
      session === moved ? { ...session, channelId: looseChats } : session,
    ),
  }
}

export interface SampleChatPlaces {
  readonly chatPlaces: ChatPlaces
  readonly cloudPlaces: CloudPlaces
  readonly linkedFolders: LinkedFolders
  readonly moved: <Source extends WorkspaceSource>(source: Source) => Source
}

export function sampleChatPlaces(search: string): SampleChatPlaces | undefined {
  const name = new URLSearchParams(search).get("chat-place")
  if (name === null) return undefined
  if (!Object.hasOwn(scenes, name))
    throw new Error(
      `No sample is named chat-place=${name}. Pick one of: ${Object.keys(scenes).join(", ")}`,
    )
  const scene = scenes[name]
  let places: readonly ChatPlace[] = scene
    ? [{ sessionId: sampleMovedChat, ...scene }]
    : []
  let linked: readonly string[] = ["/Users/sam/Documents/Brand guidelines"]
  const listeners = new Set<() => void>()
  return {
    chatPlaces: {
      current: () => places,
      read: async () => places,
      subscribe: () => () => {},
      move: async () => "This chat’s folder is too large to move.",
    },
    linkedFolders: {
      list: async () => linked,
      link: async (_channelId, path) => {
        linked = [...linked, path]
      },
      unlink: async (_channelId, path) => {
        linked = linked.filter((each) => each !== path)
      },
      answer: async (_askId, allow) => {
        const asked = places.flatMap(({ folderAsk }) => folderAsk?.path ?? [])
        if (allow) linked = [...linked, ...asked]
        places = places.map((place) => ({ ...place, folderAsk: null }))
        for (const tell of listeners) tell()
      },
    },
    cloudPlaces: {
      chosen: async () => "boat",
      connect: async () => "connected",
      box: async () => ({ gatewayId: "sample-box-gateway", boxId }),
      reach: async () => {},
      identity: async () => "sample-mac",
    },
    moved: (source) => ({
      ...source,
      subscribe: (listener) => {
        const tell = () => listener({ kind: "chat-places", places })
        const stop = source.subscribe(listener)
        listeners.add(tell)
        return () => {
          listeners.delete(tell)
          stop()
        }
      },
      index: async () => {
        const index = await source.index()
        return {
          ...(name === "loose" ? outsideProjects(index) : index),
          chatPlaces: places,
        }
      },
    }),
  }
}
