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
