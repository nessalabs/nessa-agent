import { page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Shares/Shared place",
  about: "A place another person shared, reached on their gateway, live or away.",
  widths: [1280],
} satisfies Feature

const shared = (query: string) =>
  page(`/shares-preview.html${query}`, { height: 800, ready: ".place-view" })

export const NotReached = { render: shared("") }
export const Reached = { render: shared("?reached=1") }
export const ReachedAway = { render: shared("?reached=1&away=1"), tags: ["error"] }
export const SharedWork = { render: shared("?scenario=shared-work") }
export const ShareDialog = {
  render: page("/shares-preview.html?view=share", {
    height: 800,
    ready: ".shares-dialog",
  }),
}
export const LeadNotListed = { render: shared("?lead=unlisted"), tags: ["empty"] }
