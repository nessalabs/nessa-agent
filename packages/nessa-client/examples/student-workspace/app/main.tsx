import * as React from "react"
import { createRoot } from "react-dom/client"

import "@nessa-ui/react/app.css"
import "./styles.css"

import { App } from "./App"
import { hostBridge } from "./host"

type Theme = "light" | "dark"

function applyTheme(theme: unknown) {
  if (theme !== "light" && theme !== "dark") return
  const root = document.documentElement
  root.dataset.theme = theme
  root.classList.toggle("dark", theme === "dark")
  root.style.colorScheme = theme
}

function applyTokens(tokens: unknown) {
  if (!tokens || typeof tokens !== "object") return
  const style = document.documentElement.style
  for (const [name, value] of Object.entries(tokens)) {
    if (!/^--[A-Za-z0-9-]+$/.test(name)) continue
    if (typeof value !== "string" || value.length > 512) continue
    if (/[{};]|\burl\s*\(/i.test(value)) continue
    style.setProperty(name, value)
  }
}

function handleHostContext(payload: unknown) {
  if (!payload || typeof payload !== "object") return
  const context = payload as Record<string, unknown>
  if (Object.hasOwn(context, "theme")) applyTheme(context.theme)
  if (Object.hasOwn(context, "tokens")) applyTokens(context.tokens)
  const styles = context.styles
  if (styles && typeof styles === "object" && Object.hasOwn(styles, "variables")) {
    applyTokens((styles as Record<string, unknown>).variables)
  }
}

function initialTheme(): Theme {
  const preset = document.documentElement.dataset.theme
  if (preset === "dark" || preset === "light") return preset
  const hostCss = document.getElementById("nessa-host-tokens")?.textContent ?? ""
  if (/color-scheme\s*:\s*dark\b/i.test(hostCss)) return "dark"
  if (/color-scheme\s*:\s*light\b/i.test(hostCss)) return "light"
  const param = new URLSearchParams(window.location.search).get("theme")
  if (param === "dark" || param === "light") return param
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"
}

window.addEventListener("message", (event) => {
  const data: unknown = event.data
  if (!data || typeof data !== "object") return
  const message = data as Record<string, unknown>
  if (
    message.jsonrpc === "2.0" &&
    (message.method === "nessa/host-context" ||
      message.method === "ui/notifications/host-context-changed")
  ) {
    handleHostContext(message.params)
  } else if (message.type === "nessa:host-context") {
    handleHostContext(message)
  }
})

applyTheme(initialTheme())

new MutationObserver(() => {
  const theme = document.documentElement.dataset.theme
  if (theme === "dark" || theme === "light") {
    document.documentElement.classList.toggle("dark", theme === "dark")
    document.documentElement.style.colorScheme = theme
  }
}).observe(document.documentElement, {
  attributes: true,
  attributeFilter: ["data-theme"],
})

const container = document.getElementById("root")
const host =
  window.parent === window
    ? undefined
    : hostBridge({
        post: (message) => window.parent.postMessage(message, "*"),
        listen: (handler) =>
          window.addEventListener("message", (event) => {
            if (event.source === window.parent) handler(event.data)
          }),
      })

if (container) createRoot(container).render(<App clock={() => Date.now()} host={host} />)
