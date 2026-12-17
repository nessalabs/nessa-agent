import { matrix, page, type Feature } from "@nessalabs/lightbox"
import { previewStates } from "./fixture/states"

export default {
  title: "Settings/Enterprise",
  about:
    "Settings › Enterprise from enterprise.status answers: alone, in an enterprise, a view too old, more organizations than shown, and each refusal.",
  widths: [1000],
} satisfies Feature

export const States = matrix(
  { state: [...previewStates] },
  page(({ state }) => `/enterprise-preview.html?state=${state}`, {
    height: 760,
    ready: "[data-settings-enterprise]",
  }),
)
