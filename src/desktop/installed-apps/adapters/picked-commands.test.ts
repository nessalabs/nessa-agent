import { describe, expect, it, vi } from "vitest"
import { pickedCommands } from "./picked-commands"

const page = { appId: "notes", view: "aside" }
const other = { appId: "notes", view: "home" }
const picked = (conversationId: string) => ({
  id: "side-chat",
  reference: { kind: "session" as const, sessionId: conversationId },
})

describe("commands picked and not yet told", () => {
  it("[PLUGCMD-003|unit|newest-pick-waits] keeps one for a page, the newest, and gives it once", () => {
    const commands = pickedCommands()
    commands.pick(page, picked("c1"))
    commands.pick(page, picked("c2"))
    expect(commands.take(other)).toBeUndefined()
    expect(commands.take(page)).toEqual(picked("c2"))
    expect(commands.take(page)).toBeUndefined()
  })

  it("says one is waiting to whoever shows that page", () => {
    const commands = pickedCommands()
    const waiting = vi.fn()
    const elsewhere = vi.fn()
    commands.watch(page, waiting)
    commands.watch(other, elsewhere)
    commands.pick(page, picked("c1"))
    expect(waiting).toHaveBeenCalledTimes(1)
    expect(elsewhere).not.toHaveBeenCalled()
  })

  it("[PLUGCMD-003|unit|closed-page-drops-its-pick] drops one whose page closed before it was told", async () => {
    const commands = pickedCommands()
    const close = commands.watch(page, () => {})
    commands.pick(page, picked("c1"))
    close()
    await Promise.resolve()
    expect(commands.take(page)).toBeUndefined()
    commands.pick(page, picked("c2"))
    expect(commands.take(page)).toEqual(picked("c2"))
  })

  it("keeps one while the page is only drawn again", async () => {
    const commands = pickedCommands()
    const close = commands.watch(page, () => {})
    commands.pick(page, picked("c1"))
    close()
    const waiting = vi.fn()
    commands.watch(page, waiting)
    await Promise.resolve()
    expect(commands.take(page)).toEqual(picked("c1"))
    commands.pick(page, picked("c2"))
    expect(waiting).toHaveBeenCalledTimes(1)
  })

  it("[APPREF-004|unit|pick-lets-its-page-open, one-pick-opens-once] lets the page it was picked for open one thing, once it is told", () => {
    const commands = pickedCommands()
    expect(commands.openPass(page)).toBeUndefined()
    commands.pick(page, picked("c1"))
    expect(commands.openPass(page)).toBeUndefined()
    commands.take(page)
    expect(commands.openPass(page)).toBeDefined()
    expect(commands.openPass(other)).toBeUndefined()
    commands.settled(other)
    expect(commands.openPass(page)).toBeDefined()
    commands.settled(page)
    expect(commands.openPass(page)).toBeUndefined()
  })

  it("[APPREF-004|unit|acting-elsewhere-ends-it] ends that when the person acts, picks again, or closes the page", async () => {
    const commands = pickedCommands()
    const pickAndTell = (at: typeof page) => {
      commands.pick(at, picked("c1"))
      commands.take(at)
      expect(commands.openPass(at)).toBeDefined()
    }
    pickAndTell(page)
    commands.personActed()
    expect(commands.openPass(page)).toBeUndefined()
    pickAndTell(page)
    pickAndTell(other)
    expect(commands.openPass(page)).toBeUndefined()
    const close = commands.watch(page, () => {})
    pickAndTell(page)
    close()
    await Promise.resolve()
    expect(commands.openPass(page)).toBeUndefined()
  })
})
