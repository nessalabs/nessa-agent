import { page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Transcript/Sample transcripts",
  about: "The transcript preview page: tool runs, searches and messages side by side.",
  widths: [1280],
} satisfies Feature

export const Samples = {
  render: page("/transcript-preview.html", { height: 900, ready: "#root > *" }),
}
export const Messages = {
  render: page("/messages-preview.html", { height: 800, ready: "#root > *" }),
}
export const MessageIcons = {
  render: page("/messages-preview.html?icons", { height: 800, ready: "#root > *" }),
}
