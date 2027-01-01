import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { waitFor } from "../../src/index.ts"
import { STEP_MS } from "../../turns/turns.ts"
import { giveMicrophone, openMicrophones, say } from "./dictation.ts"

interface Screen {
  app?: string
  text?: string
  keysHeld?: boolean
}

interface Thing {
  name: string
  kind: "asked" | "unsure" | "changes"
}

type AskWindow = Window & {
  __fakeHostHold: (phase: string, seen?: boolean) => number
  __fakeHostAsk: { barDone: number; notSent: number }
  __fakeHostScreen: (field: Screen | null) => void
  __fakeHostScreenNow: () => { text: string | null; turns: number }
  __fakeHostOtherApp: () => void
  __fakeHostThing: (thing: Thing | null) => void
  __fakeHostClicked: () => number
  __fakeHostClickEnds: (by: "time") => void
  __fakeHostCard: {
    copied: string | null
    hasKeys: boolean
    drawn: ({ at: { x: number; y: number } | null } | null)[]
  }
}

export const hold = (page: Page, phase: "held" | "let-go" | "cancelled") =>
  page.evaluate((next) => (window as unknown as AskWindow).__fakeHostHold(next), phase)

export const askHost = (page: Page) =>
  page.evaluate(() => (window as unknown as AskWindow).__fakeHostAsk)

export const showField = (panel: Page, field: Screen | null) =>
  panel.evaluate((next) => (window as unknown as AskWindow).__fakeHostScreen(next), field)

export const fieldNow = (panel: Page) =>
  panel.evaluate(() => (window as unknown as AskWindow).__fakeHostScreenNow())

export const showThing = (panel: Page, thing: Thing | null) =>
  panel.evaluate((next) => (window as unknown as AskWindow).__fakeHostThing(next), thing)

export const clicksMade = (panel: Page) =>
  panel.evaluate(() => (window as unknown as AskWindow).__fakeHostClicked())

export const countdownEnds = (panel: Page) =>
  panel.evaluate(() => (window as unknown as AskWindow).__fakeHostClickEnds("time"))

export const cardPlace = (card: Page) =>
  card.evaluate(() => {
    const drawn = (window as unknown as AskWindow).__fakeHostCard.drawn.at(-1)
    return drawn?.at ?? null
  })

export async function strokeShows(card: Page, at: number, color: string): Promise<void> {
  const shows = await card.waitForFunction(
    (nth) => {
      const mark = document.querySelectorAll(".screen-card-marks g")[nth]
      const ink = mark?.querySelector("path:not([data-edge])")
      if (!mark || !ink || getComputedStyle(mark).opacity !== "1") return null
      const { stroke, strokeDashoffset } = getComputedStyle(ink)
      return parseFloat(strokeDashoffset) === 0 ? stroke : null
    },
    at,
    { timeout: STEP_MS },
  )
  assert.equal(await shows.jsonValue(), color)
}

export const anotherAppComes = (card: Page) =>
  card.evaluate(() => (window as unknown as AskWindow).__fakeHostOtherApp())

export const cardLeaves = (card: Page) =>
  card
    .locator(".screen-card-in:not([data-in])")
    .waitFor({ state: "attached", timeout: STEP_MS })

export const cardHasKeys = (card: Page) =>
  card.evaluate(() => (window as unknown as AskWindow).__fakeHostCard.hasKeys)

export const copiedFrom = (card: Page) =>
  card.evaluate(() => (window as unknown as AskWindow).__fakeHostCard.copied)

export async function openPanelPage(options: {
  beside: Page
  path: string
  height: number
  endpoint: string
  credential: string
  errors: string[]
}): Promise<Page> {
  const { origin } = new URL(options.beside.url())
  const page = await options.beside.context().newPage()
  page.on("pageerror", (error) => options.errors.push(error.message))
  await page.setViewportSize({ width: 420, height: options.height })
  await page.addInitScript(gatewayHost, {
    endpoint: options.endpoint,
    credential: options.credential,
    panel: true,
  })
  await page.goto(`${origin}/${options.path}`, { waitUntil: "domcontentloaded" })
  await giveMicrophone(page)
  return page
}

export async function askAloud(
  bar: Page,
  words: string,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    () => hold(bar, "held"),
    (heard) => heard > 0,
    abort,
    "the bar to hear the keys",
  )
  await bar.getByText("Listening…").waitFor({ timeout: STEP_MS })
  await say(bar, words)
  await bar.getByText(words).waitFor({ timeout: STEP_MS })
  assert.equal(await bar.getByRole("img").count(), 0, "the bar shows no picture")
  await hold(bar, "let-go")
  await bar.locator(".ask-bar:empty").waitFor({ state: "attached", timeout: STEP_MS })
  assert.equal(await openMicrophones(bar), 0)
}
