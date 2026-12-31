import { AttachmentResource } from "../../conversation/testing"
// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

vi.mock("../../conversation", () => import("../../conversation/testing"))

import { AgentNotification } from "@nessa-ui/react/agent-notification"
import type { FileAttachment } from "../../conversation/testing"
import { AttachmentNotices } from "./attachment-notices"
import { ComposerNotices } from "./composer-notices"
import { SpeechNotice } from "./speech-notice"

const failedUpload: FileAttachment = {
  type: "file",
  placementId: "b",
  upload: { status: "failed", reason: "unavailable" },
  resource: AttachmentResource.create({
    name: "b.png",
    mimeType: "image/png",
    size: 3,
    previewUrl: "blob:test",
    path: null,
  }),
}

const install = vi.fn()
const dismissLink = vi.fn()
const dismissSpeech = vi.fn()
const retryConversation = vi.fn()

function worstCase() {
  return React.createElement(ComposerNotices, {
    link: React.createElement(AgentNotification, {
      className: "mb-2",
      state: "disconnected",
      title: "Link didn't open",
      description: "Nothing here could open that address.",
      dismissLabel: "Dismiss",
      onDismiss: dismissLink,
    }),
    speech: React.createElement(SpeechNotice, {
      notice: { title: "The microphone may still be on", body: "Quit Nessa." },
      onDismiss: dismissSpeech,
    }),
    update: React.createElement(AgentNotification, {
      className: "mb-2",
      state: "disconnected",
      title: "Update available",
      description: "9.9.9",
      retryLabel: "Install",
      onRetry: install,
    }),
    attachments: React.createElement(AttachmentNotices, {
      canChoosePaths: true,
      refusal: {
        reason: "file-too-large",
        files: [{ name: "holiday.mp4", type: "video/mp4" }],
      },
      files: [failedUpload],
      imageInput: true,
      onRetryUploads: () => {},
      onChooseFiles: () => {},
      onDismissRefusal: () => {},
    }),
    session: React.createElement(AgentNotification, {
      className: "mb-2",
      state: "disconnected",
      title: "Chat needs attention",
      description: "The saved sign-in could not be restored.",
    }),
    conversation: React.createElement(AgentNotification, {
      className: "mb-2",
      state: "disconnected",
      title: "Message didn't send",
      retryLabel: "Retry message",
      onRetry: retryConversation,
    }),
  })
}

let container: HTMLDivElement
let root: Root

const region = () => container.querySelector<HTMLElement>(".nessa-composer-notices")!
const titles = () =>
  [...region().querySelectorAll('[data-slot="agent-notification"]')].map(
    (card) => card.querySelector("[aria-live] > div")?.textContent ?? "",
  )
const button = (label: string) =>
  region().querySelector<HTMLButtonElement>(`[aria-label="${label}"]`)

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

it("says all of them at once, in the order this component declares", async () => {
  await React.act(async () => {
    root.render(worstCase())
  })
  expect(titles()).toEqual([
    "Link didn't open",
    "Update available",
    "The microphone may still be on",
    "Image didn't upload",
    "File is too large",
    "Chat needs attention",
    "Message didn't send",
  ])
})

it("keeps every action in the strip, and in tab order behind the strip's own stop", async () => {
  await React.act(async () => {
    root.render(worstCase())
  })
  for (const label of ["Dismiss", "Retry", "Install", "Retry message"]) {
    const action = button(label)
    expect(action, label).not.toBeNull()
    expect(action!.getAttribute("aria-disabled"), label).toBeNull()
    expect(action!.getAttribute("tabindex"), label).toBeNull()
  }
  await React.act(async () => {
    button("Install")!.click()
  })
  expect(install).toHaveBeenCalledOnce()

  expect(region().tabIndex).toBe(0)
  expect(region().getAttribute("role")).toBe("group")
  expect(region().getAttribute("aria-label")).toBe("Notices")
})

it("draws a ring on the stop it adds", async () => {
  await React.act(async () => {
    root.render(worstCase())
  })
  const classes = [...region().classList]
  expect(classes).not.toContain("outline-none")
  expect(classes).toEqual(
    expect.arrayContaining([
      "focus-visible:outline-2",
      "focus-visible:outline-offset-2",
      "focus-visible:outline-ring",
    ]),
  )
})

it("leaves nothing behind when there is nothing to say", async () => {
  await React.act(async () => {
    root.render(
      React.createElement(ComposerNotices, {
        link: null,
        speech: null,
        update: null,
        attachments: React.createElement(AttachmentNotices, {
          canChoosePaths: true,
          refusal: null,
          files: [],
          imageInput: true,
          onRetryUploads: () => {},
          onChooseFiles: () => {},
          onDismissRefusal: () => {},
        }),
        session: null,
        conversation: null,
      }),
    )
  })
  expect(region().childNodes).toHaveLength(0)
})
