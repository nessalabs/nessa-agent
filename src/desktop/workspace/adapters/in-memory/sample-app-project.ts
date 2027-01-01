import type { AgentView } from "../../../../conversation"
import { servicesView, type Companion } from "../../model/companion"
import { sampleToolsAsk } from "../../../tools/adapters/sample-tools"
import type { MoreSample } from "./sample-workspace"
import { exchange, models, type SampleSession } from "./sample-content"

export const sampleAppProject = "study-app"

const scenes = { none: 0, few: 3, many: 40 } as const

export const sampleAppScenes: readonly string[] = Object.keys(scenes)

const keyAsk: AgentView = {
  viewId: "0123456789abcdef0123456789abcdef",
  version: "1.0",
  state: "open",
  kind: "key",
  key: {
    name: "STRIPE_SECRET_KEY",
    service: "Stripe",
    why: "to take test payments",
  },
  actions: [
    { id: "ready", label: "It is ready", answer: "$STRIPE_SECRET_KEY is ready." },
    { id: "not_now", label: "Not now", answer: "Not now." },
  ],
  fallback: "This chat needs STRIPE_SECRET_KEY, a key from Stripe.",
}

const toolsAsk: AgentView = {
  viewId: sampleToolsAsk.viewId,
  version: "1.0",
  state: "open",
  kind: "tools",
  tools: {
    names: [...sampleToolsAsk.tools],
    why: "It has a web server and a database.",
  },
  fallback: "Tools for this project",
}

const asks: ReadonlyMap<string | null, AgentView> = new Map([
  ["keys", keyAsk],
  ["tools", toolsAsk],
])

const beside: Readonly<Record<string, readonly Companion[]>> = {
  keys: [],
  tools: [],
  database: [],
  copies: [],
  api: [],
  servers: [],
  services: [
    {
      appId: null,
      view: servicesView,
      at: "1",
      title: "Services",
      status: "3 running",
    },
  ],
  one: [
    {
      appId: "lab-notes",
      view: "bench",
      title: "Incubator camera",
      status: "37.0 °C, steady",
    },
  ],
  several: [
    {
      appId: "lab-notes",
      view: "bench",
      title: "Incubator camera",
      status: "37.0 °C, steady",
    },
    {
      appId: "student-workspace",
      view: "gone",
      title:
        "A week of revision for biology, chemistry and the spoken part of the French exam",
      status: "Updating the timetable from the school’s calendar",
    },
    { appId: "student-workspace", view: "gone", title: "Notes" },
    { appId: "student-workspace", view: "later", title: "Reading list" },
    { appId: "lab-notes", view: "later", title: "Centrifuge", status: "Spinning" },
  ],
}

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
  const standing = asked.get("beside")
  if (standing !== null && !Object.hasOwn(beside, standing))
    throw new Error(
      `No sample is named beside=${standing}. Pick one of: ${Object.keys(beside).join(", ")}`,
    )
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
        ...(standing === "copies" ? { status: "idle" } : {}),
        ...(at === 0 && standing !== null ? { companions: beside[standing] } : {}),
        id: `study-chat-${at + 1}`,
        channelId: sampleAppProject,
        model: models.sonnet,
        updated: chat.updated + again * 60 * 24 * 7,
        messages: exchange(
          chat.title,
          chat.preview,
          chat.updated + again * 60 * 24 * 7,
        ).map((entry) => {
          const [from, minutes, parts, more] = entry
          const view = asks.get(standing)
          return at === 0 && view && from === "agent"
            ? ([from, minutes, parts, { ...more, views: [view] }] as const)
            : entry
        }),
      }
    }),
  }
}
