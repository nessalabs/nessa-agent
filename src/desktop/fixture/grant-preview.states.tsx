import { page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Onboarding/Grant a permission",
  about: "The macOS drag-to-grant guide card and its drop target, at each stage.",
  widths: [1000],
} satisfies Feature

export const EveryStage = {
  render: page("/grant-preview.html", { height: 900, ready: "#root > *" }),
}
