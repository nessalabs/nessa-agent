import { describe, expect, it } from "vitest"
import type { DesktopStore } from "../../../store"
import { startChatOutOfSight } from "../../../workspace/adapters/store/commands"
import { DEFAULT_CHANNEL_ID } from "../../../workspace/model/gateway-id"
import { fakeSource, ready, settle, shown, testIndex } from "../../../workspace/testing"
import { guideWriter } from "./guide-writer"

const pull = ["Mira/Site", 7] as const

async function opened() {
  const index = testIndex()
  const outside = { ...index.channels[1]!, id: DEFAULT_CHANNEL_ID }
  const { store, source } = await ready(
    fakeSource({ ...index, channels: [...index.channels, outside] }),
  )
  return { store, source, guides: guideWriter(store as unknown as DesktopStore) }
}

describe("guideWriter", () => {
  it("starts one chat for a pull request, and leaves the screen as it was", async () => {
    const { store, source, guides } = await opened()
    const before = shown(store)
    const known = Object.keys(store.getState().workspace.sessions)
    expect(guides.work(...pull)).toBe("none")
    expect(guides.write(...pull)).toBe(true)
    expect(guides.write("mira/site", 7)).toBe(true)
    await settle()
    const started = Object.keys(store.getState().workspace.sessions).filter(
      (id) => !known.includes(id),
    )
    expect(started).toHaveLength(1)
    expect(store.getState().workspace.sessions[started[0]!]?.channelId).toBe(
      DEFAULT_CHANNEL_ID,
    )
    expect(shown(store)).toEqual(before)
    expect(guides.work("mira/site", 7)).toBe("writing")
    expect(guides.work("mira/site", 8)).toBe("none")
    expect(source).toBeDefined()
    guides.openChat(...pull)
    expect(shown(store)).toContain(started[0])
  })

  it("leaves no draft behind when the message is not taken", async () => {
    const { store } = await opened()
    const { drafts } = store.getState().workspace
    expect(
      store.dispatch(
        startChatOutOfSight({
          channelId: DEFAULT_CHANNEL_ID,
          text: "x".repeat(8_000_000),
        }),
      ),
    ).toBeNull()
    expect(store.getState().workspace.drafts).toEqual(drafts)
  })
})
