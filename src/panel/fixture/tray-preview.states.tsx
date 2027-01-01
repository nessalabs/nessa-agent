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
export const CommandQuestion = {
  render: page("/tray-preview.html?permission=command", { height: 520, ready: "main" }),
}
export const PushQuestion = {
  render: page("/tray-preview.html?permission=push", { height: 520, ready: "main" }),
}
export const SecretQuestion = {
  render: page("/tray-preview.html?permission=secret", { height: 520, ready: "main" }),
}
export const SeveralQuestion = {
  render: page("/tray-preview.html?permission=several", { height: 520, ready: "main" }),
}
export const LastMinuteQuestion = {
  render: page("/tray-preview.html?permission=ending", { height: 520, ready: "main" }),
}
export const LoadingQuestion = {
  render: page("/tray-preview.html?permission=loading", { height: 520, ready: "main" }),
}
export const LoadFailedQuestion = {
  render: page("/tray-preview.html?permission=failed", { height: 520, ready: "main" }),
}
export const AutoAccessQuestion = {
  render: page("/tray-preview.html?permission=auto", { height: 520, ready: "main" }),
}
export const FullAccessQuestion = {
  render: page("/tray-preview.html?permission=full", { height: 520, ready: "main" }),
}
export const OpenCards = {
  render: page("/tray-preview.html?quiet&open=many", { height: 760, ready: "main" }),
}
export const TwoOpenCards = {
  render: page("/tray-preview.html?quiet&open=two", { height: 760, ready: "main" }),
}
export const Drawing = {
  render: page("/tray-preview.html?drawing", { height: 520, ready: "main" }),
}
export const WeatherRain = {
  render: page("/tray-preview.html?weather=rain", { height: 520, ready: "main" }),
}
export const WeatherOver = {
  render: page("/tray-preview.html?weather=over", { height: 520, ready: "main" }),
}
export const FlightInTheAir = {
  render: page("/tray-preview.html?weather=air", { height: 520, ready: "main" }),
}
export const FlightLanded = {
  render: page("/tray-preview.html?weather=landed", { height: 520, ready: "main" }),
}
