import type { MoreSample } from "./sample-workspace"
import { exchange, models, type SampleSession } from "./sample-content"

export const sampleAppProject = "study-app"

const scenes = { none: 0, few: 3, many: 40 } as const

export const sampleAppScenes: readonly string[] = Object.keys(scenes)

const chats: readonly Pick<SampleSession, "title" | "status" | "updated" | "preview">[] =
  [
    {
      title: "Plan the week before the biology exam",
      status: "running",
      updated: 1,
      preview:
        "Putting the cell cycle before genetics, since the cards on it are the weakest.",
    },
    {
      title: "Cards for chapter 7",
      updated: 42,
      preview: "24 cards from the chapter, six of them on meiosis.",
    },
    {
      title: "Explain the Krebs cycle",
      updated: 60 * 26,
      preview:
        "Each turn takes in one acetyl group and gives back two of carbon dioxide.",
    },
  ]

export function sampleAppProjectScene(
  search: string,
): (MoreSample & { readonly pinned: boolean; readonly ownNewTab: boolean }) | undefined {
  const asked = new URLSearchParams(search)
  const name = asked.get("appChats")
  if (name === null) return undefined
  if (!Object.hasOwn(scenes, name))
    throw new Error(
      `No sample is named appChats=${name}. Pick one of: ${sampleAppScenes.join(", ")}`,
    )
  const count = scenes[name as keyof typeof scenes]
  return {
    ownNewTab: asked.get("appNewTab") === "own",
    pinned: asked.get("appPinned") !== "no",
    channels: [
      {
        id: sampleAppProject,
        name: "Student workspace",
        sectionId: "personal",
        topic: "",
        private: false,
      },
    ],
    samples: Array.from({ length: count }, (_, at): SampleSession => {
      const chat = chats[at % chats.length] ?? chats[0]
      const again = Math.floor(at / chats.length)
      return {
        ...chat,
        ...(again > 0
          ? { status: "idle", title: `${chat.title}, week ${again + 1}` }
          : {}),
        id: `study-chat-${at + 1}`,
        channelId: sampleAppProject,
        model: models.sonnet,
        updated: chat.updated + again * 60 * 24 * 7,
        messages: exchange(chat.title, chat.preview, chat.updated + again * 60 * 24 * 7),
      }
    }),
  }
}
