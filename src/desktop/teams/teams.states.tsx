import { matrix, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Teams/Team pages",
  about:
    "Teams from a fixture: the list, one team, access and owner, with invites waiting, none or failing.",
  widths: [1100],
} satisfies Feature

export const Views = matrix(
  { view: ["list", "team", "access", "owner"] },
  page(({ view }) => `/teams-preview.html?view=${view}`, {
    height: 760,
    ready: "#root > *",
  }),
)

export const Invites = matrix(
  { invites: ["none", "failed"] },
  page(({ invites }) => `/teams-preview.html?view=team&invites=${invites}`, {
    height: 760,
    ready: "#root > *",
  }),
  { tags: ["empty", "error"] },
)

const dialogs = {
  "Add people": ["team", ["Add people"]],
  "Invite someone": ["team&team=org&invites=waiting", ["Invite someone"]],
  "Add profile": ["team", ["Add profile"]],
  "Add a model key": ["team", ["Add the Anthropic key"]],
  "Move into another team": ["team", ["Team actions", "Move into another team…"]],
  "Delete team": ["team", ["Team actions", "Delete team…"]],
} as const

export const Dialogs = matrix(
  { dialog: Object.keys(dialogs) as (keyof typeof dialogs)[] },
  page(({ dialog }) => `/teams-preview.html?view=${dialogs[dialog][0]}`, {
    height: 760,
    ready: "#root > *",
  }),
  {
    tags: ["dialog"],
    play: async ({ press, find }, { dialog }) => {
      for (const label of dialogs[dialog][1]) await press(label)
      await find('[role="dialog"]')
    },
  },
)
