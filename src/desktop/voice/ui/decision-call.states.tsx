import { matrix, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Voice/Decision call",
  about:
    "MOCK: talking a waiting decision through by voice, from the Decisions view and the chat's decision card.",
  widths: [1100],
} satisfies Feature

export const States = matrix(
  {
    state: ["idle", "key", "connecting", "listening", "picked", "dropped", "card"],
  },
  page(({ state }) => `/decision-call-preview.html?state=${state}`, {
    height: 760,
    ready: "[data-decisions-view], [data-owner-ask], #root > *",
  }),
  {
    play: async ({ click, wait }, { state }) => {
      if (state === "picked") await click('[data-decisions-choice="Add a retry queue"]')
      await wait(400)
    },
  },
)
