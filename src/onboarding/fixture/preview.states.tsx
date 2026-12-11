import { page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Onboarding/Setup gate",
  about: "First run: which agents are ready, need a sign-in or are not installed.",
  widths: [1100],
} satisfies Feature

export const AgentsMixed = {
  render: page("/setup-preview.html", {
    height: 760,
    ready: ".nessa-setup-sheet, .nessa-setup-alert",
  }),
}
