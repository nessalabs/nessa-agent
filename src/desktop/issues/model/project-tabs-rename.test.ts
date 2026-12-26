import { describe, expect, it } from "vitest"
import type { FilePart } from "../../workspace/model/transcript"
import {
  chatSessions,
  openArtifact,
  renameSession,
  sessionsNamed,
  type ProjectTabs,
} from "./project-tabs"

const file = { artifactId: "one" } as FilePart

function withChat(sessionId: string, shown: boolean): ProjectTabs {
  const opened = openArtifact(
    { tabs: [], front: "" },
    { gatewayId: "local", sessionId, file },
  )
  return {
    ...opened,
    tabs: opened.tabs.map((tab) =>
      tab.kind === "artifact" ? { ...tab, chat: { ...tab.chat, shown } } : tab,
    ),
  }
}

describe("CHATMOVE-009: a chat listed under a new id", () => {
  it("is named by an artifact whether its chat is shown or hidden", () => {
    expect(chatSessions(withChat("a", false))).toEqual([])
    for (const shown of [true, false]) {
      expect(sessionsNamed(withChat("a", shown))).toEqual(["a"])
      const renamed = renameSession(withChat("a", shown), "a", "b")
      expect(sessionsNamed(renamed)).toEqual(["b"])
    }
  })
})
