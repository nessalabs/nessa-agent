// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { beforeAll, afterEach, beforeEach, expect, it, vi } from "vitest"

vi.mock("../../conversation", () => import("../../conversation/testing"))
vi.mock("../../host", () => ({
  chooseAttachmentFiles: () => Promise.resolve(null),
  readAttachmentBytes: () => Promise.resolve(null),
  hasNativeHost: () => true,
  onSetupRecorded: () => Promise.resolve(() => {}),
  onAttachmentReadying: () => Promise.resolve(() => {}),
  onAttachmentBatch: () => Promise.resolve(() => {}),
}))

import { createDependencies } from "../../composition/dependencies"
import {
  attachFiles,
  bindConversation,
  followConversation,
  scenarioEffects,
  useConversation,
  type ConversationFollower,
  type ConversationView,
} from "../../conversation/testing"
import { makeStore } from "../../store"
import { useAttachmentUploads } from "./use-attachment-uploads"
import { useFileAttachments } from "./use-file-attachments"

const DIGEST = `sha256:${"ab".repeat(32)}`
const stored = { digest: `sha256:${"ef".repeat(32)}`, mimeType: "image/jpeg", size: 2 }

let hook: ReturnType<typeof useFileAttachments>
function Surface({ resources }: { resources: never }) {
  const chat = useConversation()
  hook = useFileAttachments(chat, resources)
  useAttachmentUploads(chat, resources, async () => DIGEST)
  return null
}

let container: HTMLDivElement
let root: Root
const objectUrls = URL as unknown as {
  createObjectURL?: (bytes: Blob) => string
  revokeObjectURL?: (url: string) => void
}

async function mounted(imageInput: boolean | undefined) {
  const echo = scenarioEffects("echo")
  const stage = vi.fn(async () => stored)
  const dependencies = createDependencies({
    conversation: {
      ...echo,
      stageAttachment: stage as never,
      follow: (id: string, follower: ConversationFollower) =>
        echo.follow(id, {
          view: (view: ConversationView) =>
            follower.view({
              ...view,
              capabilities: { ...view.capabilities, imageInput },
            } as ConversationView),
          failed: follower.failed,
        }),
    } as never,
  })
  const store = makeStore(dependencies)
  await React.act(async () => {
    root.render(
      React.createElement(Provider, {
        store,
        children: React.createElement(Surface, {
          resources: dependencies.attachments as never,
        }),
      }),
    )
  })
  await echo.create("c0")
  await React.act(async () => {
    store.dispatch(bindConversation({ id: "c0", serverId: "c0" }))
    await store.dispatch(followConversation("c0"))
  })
  const draft = () => store.getState().conversation.conversations[0]!.draft
  return { store, stage, draft, dependencies }
}

const screenshot = () => new File(["png"], "screenshot.png", { type: "image/png" })

beforeAll(async () => {
  await import("./attachment-preview")
}, 30_000)

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  objectUrls.createObjectURL = vi.fn(() => "blob:test")
  objectUrls.revokeObjectURL = vi.fn()
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
  delete objectUrls.createObjectURL
  delete objectUrls.revokeObjectURL
})

it("refuses an image for a model that takes none, before spending an upload", async () => {
  const { stage, draft } = await mounted(false)

  await React.act(async () => hook.addFiles([screenshot()]))

  expect(draft()).toEqual([])
  expect(stage).not.toHaveBeenCalled()
  expect(hook.refusal).toEqual({ reason: "images-not-supported" })
})

it("takes the same image when the gateway has not answered yet", async () => {
  const { stage, draft } = await mounted(undefined)

  await React.act(async () => hook.addFiles([screenshot()]))

  expect(draft()).toHaveLength(1)
  expect(hook.refusal).toBe(null)
  await React.act(async () => {})
  expect(stage).toHaveBeenCalled()
})

it("takes it, and uploads it, for a model that does", async () => {
  const { stage, draft } = await mounted(true)

  await React.act(async () => hook.addFiles([screenshot()]))

  expect(draft()).toHaveLength(1)
  expect(hook.refusal).toBe(null)
  await React.act(async () => {})
  expect(stage).toHaveBeenCalled()
})

it("starts no upload for an image sitting on a draft the answer says no to", async () => {
  const { store, stage, draft, dependencies } = await mounted(false)

  const [attachment] = dependencies.attachments.add([screenshot()])
  await React.act(async () => {
    store.dispatch(attachFiles({ files: [attachment!], conversationId: "c0" }))
  })
  await React.act(async () => {})

  expect(draft()).toHaveLength(1)
  const file = draft()[0]
  expect(file?.type === "file" && file.upload.status).toBe("not-started")
  expect(stage).not.toHaveBeenCalled()
})

it("still uploads one sitting on a draft nobody has answered for", async () => {
  const { store, stage, dependencies } = await mounted(undefined)

  const [attachment] = dependencies.attachments.add([screenshot()])
  await React.act(async () => {
    store.dispatch(attachFiles({ files: [attachment!], conversationId: "c0" }))
  })
  await React.act(async () => {})

  expect(stage).toHaveBeenCalled()
})
