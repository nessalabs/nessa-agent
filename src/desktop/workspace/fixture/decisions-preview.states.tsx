import { matrix, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Decisions/Decisions",
  about:
    "The Decisions view: one question, answering by voice or text, and the overview.",
  widths: [1100],
} satisfies Feature

const states = [
  "queue",
  "folded",
  "folder",
  "folder-chosen",
  "folder-typed",
  "folder-sending",
  "listening",
  "filled",
  "held",
  "transcript",
  "rethink",
  "why",
  "offer",
  "saved",
  "overview",
  "overview-filter",
  "overview-project",
  "overview-gateway",
  "helper-settings",
  "helper-project",
  "helper-rules",
  "helper-change",
] as const

export const Views = matrix(
  { state: states },
  page(({ state }) => `/decisions-preview.html?state=${state}`, {
    height: 760,
    ready: "[data-decisions-view]",
  }),
)
