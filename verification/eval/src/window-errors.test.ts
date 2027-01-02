import assert from "node:assert/strict"
import { EventEmitter } from "node:events"
import { test } from "node:test"
import type { Page } from "playwright"
import { windowErrors } from "./window-errors.ts"

const CUT = "TypeError: Importing a module script failed."

const logged = (text: string) => ({
  type: () => "error",
  location: () => ({ url: "" }),
  text: () => text,
})

function fakePage() {
  const events = new EventEmitter()
  const main = {}
  const page = Object.assign(events, { mainFrame: () => main })
  const errors = windowErrors(page as unknown as Page)
  const navigation = (frame: object) => ({
    isNavigationRequest: () => true,
    frame: () => frame,
  })
  return { events, main, errors, navigation }
}

test("an import cut off by leaving the page is no error of the window", () => {
  const { events, main, errors, navigation } = fakePage()
  events.emit("request", navigation(main))
  events.emit("pageerror", new Error(CUT))
  events.emit(
    "console",
    logged(`[nessa] the host did not keep the window failure ${CUT}`),
  )
  events.emit("console", logged(`Live documents did not load ${CUT}`))
  events.emit("pageerror", new Error("something else"))
  events.emit("framenavigated", main)
  assert.deepEqual(errors(), [`Live documents did not load ${CUT}`, "something else"])
})

test("an import that fails on a page that stays is an error", () => {
  const { events, main, errors, navigation } = fakePage()
  events.emit("pageerror", new Error(CUT))
  events.emit("request", navigation({}))
  events.emit("pageerror", new Error(CUT))
  events.emit("request", navigation(main))
  events.emit("framenavigated", main)
  events.emit("pageerror", new Error(CUT))
  events.emit("request", navigation(main))
  events.emit("requestfailed", navigation(main))
  events.emit("pageerror", new Error(CUT))
  assert.equal(errors().length, 4)
})

test("an import that fails before a navigation that fails is an error", () => {
  const { events, main, errors, navigation } = fakePage()
  events.emit("request", navigation(main))
  events.emit("pageerror", new Error(CUT))
  events.emit("requestfailed", navigation(main))
  events.emit("framenavigated", main)
  assert.deepEqual(errors(), [CUT])
})
