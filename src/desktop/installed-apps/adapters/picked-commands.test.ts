import { describe, expect, it, vi } from "vitest"
import { pickedCommands } from "./picked-commands"

const page = { appId: "notes", view: "aside" }
const other = { appId: "notes", view: "home" }
const picked = (conversationId: string) => ({
  id: "side-chat",
  reference: { kind: "chat" as const, conversationId },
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
})
