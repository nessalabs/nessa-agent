import { describe, expect, it } from "vitest"
import { openedByApp } from "./reference"

const chats: Readonly<Record<string, string>> = { mine: "app-project", other: "work" }
const reach = {
  projectId: "app-project",
  unread: () => false,
  projectOf: (id: string) => (Object.hasOwn(chats, id) ? chats[id] : undefined),
}

describe("what an app may open by reference (APPREF-001)", () => {
  it("[APPREF-001|test|own-chat-opens] opens a chat in the app's own project", () => {
    const reference = { kind: "chat", conversationId: "mine" }
    expect(openedByApp(reference, reach)).toEqual({ kind: "open", reference })
  })

  it("[APPREF-001|test|others-not-found] answers the same for another project's chat and for none", () => {
    for (const conversationId of ["other", "gone", "__proto__"])
      expect(openedByApp({ kind: "chat", conversationId }, reach)).toEqual({
        kind: "refused",
        code: "not_found",
      })
    expect(
      openedByApp(
        { kind: "chat", conversationId: "gone" },
        { ...reach, projectId: undefined },
      ),
    ).toEqual({ kind: "refused", code: "not_found" })
  })

  it("[APPREF-001|test|asked-before-the-list] says to ask again while the chats are not read yet", () => {
    for (const conversationId of ["mine", "other"])
      expect(
        openedByApp({ kind: "chat", conversationId }, { ...reach, unread: () => true }),
      ).toEqual({ kind: "refused", code: "unavailable" })
  })

  it("[APPREF-001|test|unknown-kind-refused] refuses what is not a reference it knows", () => {
    for (const asked of [
      undefined,
      null,
      "mine",
      {},
      { kind: "chat" },
      { kind: "chat", conversationId: "" },
      { kind: "file", conversationId: "mine" },
    ])
      expect(openedByApp(asked, reach)).toEqual({
        kind: "refused",
        code: "invalid_request",
      })
  })
})
