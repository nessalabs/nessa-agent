import { AttachmentResource } from "../../conversation/testing"
// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { beforeAll, afterEach, beforeEach, expect, it, vi } from "vitest"

vi.mock("../../conversation", () => import("../../conversation/testing"))

import { createDependencies } from "../../composition/dependencies"
import {
  attachFiles,
  openConversation,
  scenarioEffects,
  setActive,
  setDraft,
  SubmissionRefusedError,
  uploadChanged,
  useConversation,
  MAX_ATTACHMENT_BYTES,
  type ConversationEffects,
} from "../../conversation/testing"
import { sessionReady } from "../../session/testing"
import { makeStore } from "../../store"
import type { AttachmentResources } from "../adapters/attachment-resources"
import { AttachmentDropZone } from "./attachment-drop-zone"
import { AttachmentNotices } from "./attachment-notices"
import { useComposer } from "./use-composer"
import { useFileAttachments } from "./use-file-attachments"

const weighing = (name: string, size: number, type = "video/mp4") =>
  ({ name, size, type }) as File

const huge = () => weighing("holiday.mp4", MAX_ATTACHMENT_BYTES + 1)
const photo = () => weighing("photo.png", 1024, "image/png")

const resources: AttachmentResources = {
  add: (files) =>
    files.map((file) =>
      AttachmentResource.create({
        name: file.name,
        mimeType: file.type || "application/octet-stream",
        size: file.size,
        previewUrl: "blob:test",
        path: null,
      }),
    ),
  addChosen: (chosen) =>
    chosen.map((file) =>
      AttachmentResource.create({
        name: file.name,
        mimeType: "application/octet-stream",
        size: file.size,
        previewUrl: "",
        path: file.path,
      }),
    ),
  canAdd: () => true,
  bytes: () => undefined,
  retain: () => {},
}

const retryUploads = vi.fn()

function Surface() {
  const chat = useConversation()
  const attachments = useFileAttachments(chat, resources)
  const { submit } = useComposer(
    chat,
    () => false,
    attachments.draftSent,
    undefined,
    () => "message",
  )
  return React.createElement(AttachmentDropZone, {
    onFiles: attachments.addFiles,
    onRefused: attachments.refuse,
    children: React.createElement(
      "form",
      { onSubmit: submit },
      React.createElement("div", { "data-panel": true }),
      React.createElement("button", { type: "submit" }, "Send"),
      React.createElement(AttachmentNotices, {
        canChoosePaths: true,
        refusal: attachments.refusal,
        files: attachments.files,
        imageInput: chat.active.remote?.capabilities.imageInput,
        onRetryUploads: retryUploads,
        onChooseFiles: vi.fn(),
        onDismissRefusal: attachments.clearRefusal,
      }),
      React.createElement(
        "button",
        {
          type: "button",
          "data-remove": true,
          onClick: () => {
            const [first] = attachments.files
            if (first) attachments.remove(first.placementId)
          },
        },
        "Remove",
      ),
    ),
  })
}

let container: HTMLDivElement
let root: Root

const button = (label: string) =>
  container.querySelector<HTMLButtonElement>(`[aria-label="${label}"]`)
const announced = () =>
  [...container.querySelectorAll("[aria-live]")].map((region) => region.textContent ?? "")

async function mount(effects: Partial<ConversationEffects> = {}) {
  const store = makeStore(
    createDependencies({ conversation: { ...scenarioEffects("echo"), ...effects } }),
  )
  store.dispatch(
    sessionReady({ hello: {}, health: {} } as Parameters<typeof sessionReady>[0]),
  )
  await React.act(async () => {
    root.render(
      React.createElement(Provider, {
        store,
        children: React.createElement(Surface),
      }),
    )
  })
  return store
}

async function drop(files: readonly File[]) {
  const event = new Event("drop", { bubbles: true, cancelable: true })
  Object.defineProperty(event, "dataTransfer", {
    value: { types: ["Files"], files, items: [] },
  })
  await React.act(async () => {
    container.querySelector("[data-panel]")!.dispatchEvent(event)
  })
  await React.act(async () => {})
}

const pressSend = async () => {
  await React.act(async () => {
    container.querySelector<HTMLButtonElement>("button[type=submit]")!.click()
  })
  await React.act(async () => {})
}

const pressRemove = async () => {
  await React.act(async () => {
    container.querySelector<HTMLButtonElement>("[data-remove]")!.click()
  })
}

const draftOf = (store: ReturnType<typeof makeStore>, id = "c0") =>
  store.getState().conversation.conversations.find((item) => item.id === id)!.draft

beforeAll(async () => {
  await import("./attachment-preview")
}, 30_000)

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  window.matchMedia = ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
  vi.clearAllMocks()
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

it("says why a file was refused even when the same drop attached another", async () => {
  const store = await mount()
  await drop([photo(), huge()])
  expect(
    draftOf(store).map((part) => part.type === "file" && part.resource.name),
  ).toEqual(["photo.png"])
  expect(announced()).toEqual([expect.stringContaining("File is too large")])
  expect(announced()[0]).toContain("holiday.mp4")
})

it("says a refusal at the moment it happens, without taking a failed upload's Retry away", async () => {
  const store = await mount()
  await drop([photo()])
  const [file] = draftOf(store)
  await React.act(async () => {
    store.dispatch(
      uploadChanged({
        conversationId: "c0",
        placementId: (file as { placementId: string }).placementId,
        to: "uploading",
      }),
    )
    store.dispatch(
      uploadChanged({
        conversationId: "c0",
        placementId: (file as { placementId: string }).placementId,
        to: "failed",
        reason: "unavailable",
      }),
    )
  })
  expect(announced()).toEqual([expect.stringContaining("Image didn't upload")])

  await drop([huge()])
  const [draft, refusal] = announced()
  expect(draft).toContain("Image didn't upload")
  expect(refusal).toContain("File is too large")
  await React.act(async () => {
    button("Retry")!.click()
  })
  expect(retryUploads).toHaveBeenCalledOnce()
})

it("stops saying a refusal once a later attempt actually attached something", async () => {
  await mount()
  await drop([huge()])
  expect(announced()).toEqual([expect.stringContaining("File is too large")])
  await drop([photo()])
  expect(announced()).toEqual([])
})

it("stops saying a refusal once a file is taken off the draft", async () => {
  await mount()
  await drop([photo()])
  await drop(Array.from({ length: 21 }, (_, index) => weighing(`${index}.mp4`, 1)))
  expect(announced()).toEqual([expect.stringContaining("Too many files")])
  expect(announced()[0]).not.toContain("64 MiB")

  await pressRemove()
  expect(announced()).toEqual([])
})

it("stops saying a refusal once the draft has gone, even with no files in it", async () => {
  const store = await mount()
  await drop([huge()])
  expect(announced()).toEqual([expect.stringContaining("File is too large")])
  await React.act(async () => {
    store.dispatch(setDraft({ draft: [{ type: "text", text: "never mind" }] }))
  })
  await pressSend()
  expect(draftOf(store)).toEqual([])
  expect(announced()).toEqual([])
})

it("does not bring a refusal back when a refused send hands the draft over again", async () => {
  const store = await mount({
    submit: () => Promise.reject(new SubmissionRefusedError("attachment-not-found")),
  })
  await drop([huge()])
  expect(announced()).toEqual([expect.stringContaining("File is too large")])
  await React.act(async () => {
    store.dispatch(setDraft({ draft: [{ type: "text", text: "here you go" }] }))
  })

  await pressSend()
  const conversation = store
    .getState()
    .conversation.conversations.find((item) => item.id === "c0")!
  expect(conversation.error).toBeTruthy()
  expect(conversation.draft).toEqual([{ type: "text", text: "here you go" }])
  expect(
    conversation.turns.some((turn) => turn.from === "user" && turn.receipt === "failed"),
  ).toBe(true)
  expect(announced().join(" ")).not.toContain("File is too large")
})

it("does not say one conversation's refusal above another's composer", async () => {
  const store = await mount()
  await drop([huge()])
  expect(announced()).toEqual([expect.stringContaining("File is too large")])
  await React.act(async () => {
    store.dispatch(openConversation())
  })
  expect(announced()).toEqual([])
  await React.act(async () => {
    store.dispatch(setActive("c0"))
  })
  expect(announced()).toEqual([expect.stringContaining("File is too large")])
})

it("sends the dropped video from the report to the route that can carry it", async () => {
  await mount()
  await drop([huge()])
  expect(announced()[0]).toContain("64 MiB")
  expect(announced()[0]).toMatch(/choose it with \+/i)
  expect(button("Choose files")).not.toBeNull()
  expect(button("Retry")).toBeNull()

  await React.act(async () => {
    button("Dismiss notification")!.click()
  })
  expect(announced()).toEqual([])
})

it("offers no route for an oversized image, which every route has to carry", async () => {
  await mount()
  await drop([weighing("holiday.heic", MAX_ATTACHMENT_BYTES + 1, "")])
  expect(announced()[0]).toContain("64 MiB")
  expect(announced()[0]).not.toMatch(/\+|choos/i)
  expect(button("Choose files")).toBeNull()
})

it("keeps a refusal that the conversation, not the panel, turned the send away for", async () => {
  const store = await mount()
  await React.act(async () => {
    store.dispatch(
      attachFiles({
        files: [
          AttachmentResource.create({
            name: "notes.pdf",
            mimeType: "application/pdf",
            size: 2,
            previewUrl: "blob:test",
            path: null,
          }),
        ],
        conversationId: "c0",
      }),
    )
  })
  await drop([huge()])
  expect(announced()).toEqual([
    expect.stringContaining("File can't be sent"),
    expect.stringContaining("File is too large"),
  ])
  await pressSend()
  expect(draftOf(store)).not.toEqual([])
  expect(announced().join(" ")).toContain("File is too large")
})
