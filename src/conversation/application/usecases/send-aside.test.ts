import { expect, it } from "vitest"
import { AttachmentResource, textContent, type Conversation } from "../../model"
import { emptyLocalTabs, type LocalTabs } from "../local-tabs"
import { attachFiles, changeUpload, removeFile } from "./attachments"
import { setDraft } from "./set-draft"
import { followedChats } from "../queries/followed-chats"
import { keepsWorking } from "../queries/keeps-working"
import { readyToSendAside } from "../queries/ready-aside"
import { declineReason } from "./send-draft"
import { declineAside, moveDraftAside, takeAside } from "./send-aside"

const pictureNamed = (name: string) =>
  AttachmentResource.create({
    name,
    mimeType: "image/png",
    size: 1,
    previewUrl: `blob:${name}`,
    path: null,
  })
const picture = pictureNamed("screen.png")
const image = {
  digest: `sha256:${"a".repeat(64)}`,
  mediaType: "image/png" as const,
  size: 1,
}
const shown = { agent: "claude", model: "sonnet", approvalMode: "ask" as const }

const remote = (capabilities: { imageInput?: boolean }, running = false) =>
  ({ capabilities, running, pending: [] }) as unknown as NonNullable<
    Conversation["remote"]
  >

const typed = (words: string) =>
  setDraft(emptyLocalTabs(), { draft: textContent(words), id: "c0" })
const withPicture = () => {
  const tabs = attachFiles(typed("look"), [picture], "c0")
  return stored(tabs, "c0", "a1")
}
function stored(tabs: LocalTabs, conversationId: string, placementId: string) {
  const target = { conversationId, placementId }
  return changeUpload(changeUpload(tabs, { ...target, to: "uploading" }), {
    ...target,
    to: "stored",
    image,
  })
}
const at = (tabs: LocalTabs, index: number): Conversation => {
  const found = tabs.conversations[index]
  if (!found) throw new Error(`no tab ${index}`)
  return found
}

it("[PANELSEND-002|test|moves-the-prompt] the prompt goes to a tab behind this one", () => {
  const tabs = moveDraftAside(typed("later"), {
    id: "c0",
    content: textContent("later"),
    selection: shown,
  })
  expect(tabs.activeId).toBe("c0")
  expect(tabs.conversations).toHaveLength(2)
  expect(at(tabs, 0)).toMatchObject({ draft: [], draftReset: 1 })
  expect(at(tabs, 1)).toMatchObject({
    draft: textContent("later"),
    selection: shown,
    sendsWhenReady: true,
    phase: "idle",
  })
})

it("[PANELSEND-002|test|takes-the-model-shown] asks before it acts, whatever was chosen here", () => {
  const fresh = typed("go")
  const chosen = { ...shown, approvalMode: "full" as const }
  for (const serverConversationId of [undefined, "saved"]) {
    const item = { ...at(fresh, 0), selection: chosen, serverConversationId }
    const moved = moveDraftAside(
      { ...fresh, conversations: [item] },
      { id: "c0", content: textContent("go"), selection: shown },
    )
    expect(at(moved, 1).selection).toEqual(shown)
  }
})

it("[PANELSEND-003|test|waits-for-its-images] images are stored again for the new chat first", () => {
  const before = withPicture()
  const moved = moveDraftAside(before, { id: "c0", content: textContent("look") })
  const [, file] = at(moved, 1).draft
  expect(file).toMatchObject({ type: "file", upload: { status: "not-started" } })
  if (file?.type !== "file") throw new Error("the picture did not move")
  expect(file.placementId).not.toBe("a1")
  expect(readyToSendAside(at(moved, 1))).toBe(false)
  const { id } = at(moved, 1)
  const arrived = at(stored(moved, id, file.placementId), 1)
  expect(readyToSendAside(arrived)).toBe(false)
  const known = { ...arrived, remote: remote({ imageInput: true }) }
  expect(readyToSendAside(known)).toBe(true)
  expect(readyToSendAside({ ...known, readError: "unavailable" })).toBe(false)
  expect(readyToSendAside({ ...known, readError: "deleted" })).toBe(true)
})

it("[PANELSEND-003|test|edited-while-it-waits] a changed prompt is the person's again", () => {
  const moved = moveDraftAside(withPicture(), {
    id: "c0",
    content: textContent("look"),
  })
  const { id } = at(moved, 1)
  const same = setDraft(moved, { id, draft: textContent("look") })
  expect(at(same, 1).sendsWhenReady).toBe(true)
  const edited = setDraft(moved, { id, draft: textContent("look here") })
  expect(at(edited, 1).sendsWhenReady).toBeUndefined()
  expect(readyToSendAside(at(takeAside(moved, id), 1))).toBe(false)
  const there = { ...moved, activeId: id }
  const [, file] = at(there, 1).draft
  if (file?.type !== "file") throw new Error("the picture did not move")
  const removed = removeFile(there, file.placementId)
  expect(at(removed, 1).draft).toEqual(textContent("look"))
  expect(at(removed, 1).sendsWhenReady).toBeUndefined()
  expect(
    at(attachFiles(moved, [pictureNamed("other.png")], id), 1).sendsWhenReady,
  ).toBeUndefined()
})

it("[PANELSEND-004|test|follows-while-it-works] work is more than an answer being written", () => {
  const idle = at(typed("later"), 0)
  expect(keepsWorking(idle)).toBe(false)
  expect(keepsWorking({ ...idle, phase: "thinking", pending: "" })).toBe(true)
  expect(keepsWorking({ ...idle, sendsWhenReady: true })).toBe(true)
  expect(keepsWorking({ ...idle, remote: remote({}, true) })).toBe(true)
  const sent = (receipt: "queued" | "delivered") => ({
    ...idle,
    turns: [{ id: "t1", from: "user" as const, content: [], receipt }],
  })
  expect(keepsWorking(sent("queued"))).toBe(true)
  expect(keepsWorking(sent("delivered"))).toBe(false)
})

it("[PANELSEND-004|test|leaves-room-for-the-chat-on-screen] chats behind take only their share", () => {
  const idle = { ...at(typed("later"), 0), serverReady: true }
  const working = ["a", "b", "c"].map((id) => ({
    ...idle,
    id,
    phase: "thinking" as const,
    pending: "",
  }))
  const tabs = [...working, { ...idle, id: "shown" }]
  expect(followedChats(tabs, "shown", 2)).toEqual(["shown", "a", "b"])
  expect(followedChats(tabs, "c", 2)).toEqual(["c", "a", "b"])
  const firstDone = tabs.map((item) => (item.id === "a" ? { ...idle, id: "a" } : item))
  expect(followedChats(firstDone, "shown", 2)).toEqual(["shown", "b", "c"])
  const unsent = tabs.map((item) => ({ ...item, serverReady: false }))
  expect(followedChats(unsent, "shown", 2)).toEqual([])
})

it("[PANELSEND-003|test|refused-prompt-stays] says why a prompt cannot go", () => {
  const ask = (words: string, connected = true) =>
    declineAside(at(typed(words), 0), { content: textContent(words), connected }, true)
      ?.kind
  expect(ask("go")).toBeUndefined()
  expect(ask("go", false)).toBe("not-connected")
  expect(ask("  ")).toBe("empty-draft")
  expect(ask("a".repeat(60_000))).toBe("message-too-large")
  const failed = changeUpload(
    changeUpload(attachFiles(typed("look"), [picture], "c0"), {
      conversationId: "c0",
      placementId: "a1",
      to: "uploading",
    }),
    { conversationId: "c0", placementId: "a1", to: "failed", reason: "unavailable" },
  )
  const content = textContent("look")
  expect(declineAside(at(failed, 0), { content, connected: true }, true)?.kind).toBe(
    "upload-failed",
  )
  const held = at(withPicture(), 0)
  expect(declineAside(held, { content, connected: true }, true)).toBeNull()
  const blind = { ...held, remote: remote({ imageInput: false }) }
  expect(declineAside(blind, { content, connected: true }, true)?.kind).toBe(
    "image-input-unsupported",
  )
  const uploading = {
    ...at(attachFiles(typed("look"), [picture], "c0"), 0),
    remote: blind.remote,
  }
  expect(declineReason(uploading, { content, connected: true }, true)?.kind).toBe(
    "image-input-unsupported",
  )
})
