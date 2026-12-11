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
