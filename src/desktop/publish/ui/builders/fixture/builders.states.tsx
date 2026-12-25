import { matrix, page, type Feature, type State } from "@nessalabs/lightbox"
import type { ReactNode } from "react"
import { CloudRefused } from "../../../../cloud/model/refusal"
import type { PublishedPage } from "../../../model/page"
import type { Sharing } from "../../use-sharing"
import { Scene, type SourceChange } from "./scene"
import { DraftBar, PageBuilders } from ".."

export default {
  title: "Publish/Building together",
  about:
    "People who build one app together: who they are, a draft they try, two changes that meet, and a copy of someone's app.",
  widths: [1280, 480],
} satisfies Feature

const nothing = () => {}

const state = (
  cloud: string,
  screen: (page: PublishedPage, sharing: Sharing) => ReactNode,
  change?: SourceChange,
): State => ({
  render: () => (
    <Scene cloud={cloud} {...(change ? { change } : {})}>
      {screen}
    </Scene>
  ),
})
const builders = (page: PublishedPage, sharing: Sharing) => (
  <div className="publish-page" style={{ maxWidth: 640 }}>
    <PageBuilders
      sharing={sharing}
      page={page}
      onMerge={nothing}
      onOpenLink={nothing}
      onOpenArtifact={nothing}
    />
  </div>
)
const strip = (_: PublishedPage, sharing: Sharing) => (
  <DraftBar sharing={sharing} onMerge={nothing} />
)

export const Builders = state("build-builders", builders)
export const BuildersOneInvited = {
  ...state("build-builders", builders, (source) => ({
    people: async (id, after) => {
      const { items: people, next } = await source.people(id, after)
      return {
        items: people.map((each) =>
          each.state === "invited"
            ? {
                ...each,
                role: "build",
                name: "priyanka.subramaniam-lisbon-trip-planning@longcompanyname.example.com",
              }
            : each,
        ),
        ...(next ? { next } : {}),
      }
    },
  })),
  name: "Builders, one invited",
}
export const BuildersAsABuilder = {
  ...state("build-member", builders),
  name: "Builders, as a builder",
}
export const BuildersUnpublishedVersion = {
  ...state("publish-update", builders),
  name: "Builders, unpublished version",
}
export const BuildersGetTheApp = {
  ...state("build-invited", builders),
  name: "Builders, get the app",
}
export const BuildersOldDraft = {
  ...state("build-draft-old", builders),
  name: "Builders, old draft",
}
export const BuildersNotRead = {
  ...state("build-builders", builders, () => ({
    people: async () => {
      throw new CloudRefused({ kind: "offline" })
    },
  })),
  name: "Builders, not read",
  tags: ["error"],
}
export const BuildersAnotherDraft = {
  ...state("build-draft", builders, (source) => ({
    page: async (id) => {
      const { draft, ...page } = await source.page(id)
      if (!draft) return page
      const { version: _elsewhere, ...rest } = draft
      return { ...page, draft: { ...rest, by: "Maya" } }
    },
  })),
  name: "Builders, another builder's draft",
}
export const BuildersInviteLost = {
  ...state("build-builders", builders, () => ({
    change: async () => {
      throw new CloudRefused({ kind: "unanswered" })
    },
  })),
  name: "Builders, invite lost",
  play: async ({ type, press, find }) => {
    await type("input", "ana@example.com")
    await press("Invite")
    await find({ text: "Try again" })
  },
} satisfies State
export const Draft = state("build-draft", strip)
export const DraftPublishLost = {
  ...state("build-draft", strip, () => ({
    change: async () => {
      throw new CloudRefused({ kind: "unanswered" })
    },
  })),
  name: "Draft, publish lost",
  play: async ({ press, find }) => {
    await press("Publish draft")
    await find({ text: "Try again" })
  },
} satisfies State
export const DraftPublishRefused = {
  ...state("build-draft", strip, () => ({
    change: async () => {
      throw new CloudRefused({ kind: "paused" })
    },
  })),
  name: "Draft, publish refused",
  tags: ["error"],
  play: async ({ press, find }) => {
    await press("Publish draft")
    await find({ text: "Publishing is paused for your account." })
  },
} satisfies State
export const DraftOld = { ...state("build-draft-old", strip), name: "Draft, old" }

const dialogs = {
  "Two changes": ["cloud=build-merge"],
  "Two changes, merging": ["cloud=build-merge", "Merge with agent"],
  "Two changes, merged": ["cloud=build-merged"],
  "Two changes, merge failed": ["cloud=build-merge-failed"],
  "Two changes, publish lost": ["cloud=build-merged&answer=lost", "Publish version 5"],
  "Make a copy": ["cloud=publish-live&view=copy"],
  "Make a copy, link given": [
    "cloud=publish-live&view=copy&link&answer=waiting",
    "Make a copy",
  ],
  "Make a copy, refused": ["cloud=publish-live&view=copy&link", "Make a copy"],
} as const satisfies Record<string, readonly [query: string, press?: string]>

export const Dialogs = matrix(
  { dialog: Object.keys(dialogs) as (keyof typeof dialogs)[] },
  page(({ dialog }) => `/building-preview.html?${dialogs[dialog][0]}`, {
    height: 420,
    ready: '[role="dialog"]',
  }),
  {
    tags: ["dialog"],
    widths: [1280, 480],
    play: async ({ press }, { dialog }) => {
      const label = dialogs[dialog][1]
      if (label) await press(label)
    },
  },
)
