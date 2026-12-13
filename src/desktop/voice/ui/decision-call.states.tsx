import { matrix, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Voice/Decision call",
  about:
    "Talking a waiting decision through by voice, from the Decisions view and the chat’s decision card, on the window’s real call with a stand-in provider.",
  widths: [1100],
} satisfies Feature

export const States = matrix(
  {
    state: [
      "idle",
      "key",
      "connecting",
      "listening",
      "reading",
      "picked",
      "dropped",
      "card",
    ],
  },
  page(({ state }) => `/decision-call-preview.html?state=${state}`, {
    height: 760,
    ready: "[data-decisions-view], [data-owner-ask], #root > *",
  }),
  {
    play: async ({ wait }) => {
      await wait(400)
    },
  },
)
