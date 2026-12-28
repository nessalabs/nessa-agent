import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"
import {
  openScriptedGatewayPage,
  type ScriptedGatewayHandler,
} from "./scripted-gateway.ts"

export const TOAST = "[data-toasts] [data-toast]"

const METHODS = [
  "gateway.getHealth",
  "connection.get",
  "window.publish",
  "sessions.followList",
  "sessions.followView",
  "agents.follow",
  "follows.stop",
  "projects.list",
  "mcpServers.list",
  "agents.listDetails",
  "agents.list",
  "voice.getStatus",
  "shares.listReceived",
  "shares.getCandidates",
  "organization.getLink",
  "budgets.list",
  "credentials.list",
]

export async function openWindowOnRefusedTerminals(
  page: Page,
  { now, handle }: { now: () => number; handle: ScriptedGatewayHandler },
  abort: AbortSignal,
) {
  const consoleWarnings: string[] = []
  const scripted = await openScriptedGatewayPage(page, {
    now,
    desktopHost: true,
    methods: METHODS,
    beforeGoto: async (opened) => {
      opened.on("console", (message) => {
        if (message.type() === "warning") consoleWarnings.push(message.text())
      })
    },
    handle,
  })
  await waitFor(
    () => scripted.page.locator("[data-workspace]").count(),
    (count) => count > 0,
    abort,
    "workspace to mount",
  )
  return { scripted, toast: scripted.page.locator(TOAST), consoleWarnings }
}

export async function toastWords(page: Page) {
  const read = async (part: string) =>
    (await page.locator(`${TOAST} .desktop-notice-${part}`).innerText()).trim()
  return { title: await read("title"), body: await read("body") }
}
