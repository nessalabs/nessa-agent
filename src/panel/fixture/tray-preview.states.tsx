import { page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Panel/Tray",
  about: "The menu-bar panel's composer tray.",
  widths: [420],
} satisfies Feature

export const Tray = { render: page("/tray-preview.html", { height: 520, ready: "main" }) }
export const Quiet = {
  render: page("/tray-preview.html?quiet", { height: 520, ready: "main" }),
}
export const Ask = {
  render: page("/tray-preview.html?ask=waiting", { height: 760, ready: "main" }),
}
export const Screening = {
  render: page("/tray-preview.html?ask=screening", { height: 520, ready: "main" }),
}
