import { describe, expect, it } from "vitest"
import { initialWorkspace, type WorkspaceState } from "../workspace-state"
import type { DraftImage } from "../../model/draft-images"
import type { TurnMessage } from "../../model/transcript"
import { closeView, openView } from "./chat-details"
import { releasedImageUrls } from "./draft-images"

const image = (url: string): DraftImage => ({
  id: url,
  kind: "image",
  name: `${url}.png`,
  mimeType: "image/png",
  size: 1,
  url,
})

const sent = (images: DraftImage[]): TurnMessage => ({
  id: "m",
  role: "user",
  at: 1,
  parts: [],
  localImages: images,
})

describe("a pasted image's bytes", () => {
  it("are let go once nothing names them: not a composer, and not a message waiting to be held", () => {
    const pasted: WorkspaceState = {
      ...initialWorkspace,
      composerImages: { s: [image("a"), image("b")] },
    }
    // Sent: both now on the message, so nothing is let go.
    const sending: WorkspaceState = {
      ...pasted,
      composerImages: {},
      outbox: { s: [sent([image("a"), image("b")])] },
    }
    expect(releasedImageUrls(pasted, sending)).toEqual([])
    // The conversation holds the message: its images are the conversation's now.
    expect(releasedImageUrls(sending, { ...sending, outbox: {} })).toEqual(["a", "b"])
    // One taken off the composer goes; the other stays.
    expect(
      releasedImageUrls(pasted, { ...pasted, composerImages: { s: [image("b")] } }),
    ).toEqual(["a"])
  })

  it("are not looked at when neither the composers nor the outbox changed", () => {
    const pasted: WorkspaceState = {
      ...initialWorkspace,
      composerImages: { s: [image("a")] },
    }
    expect(
      releasedImageUrls(pasted, {
        ...pasted,
        composerText: { s: { text: "typed", revision: 1 } },
        composerRevision: 1,
      }),
    ).toEqual([])
  })
})

describe("a pasted image open in the image view", () => {
  const viewed = (state: WorkspaceState, url: string): WorkspaceState =>
    openView(state, {
      kind: "image",
      sessionId: "s",
      image: { kind: "url", name: `${url}.png`, mimeType: "image/png", size: 1, url },
    })

  it("[CHATIMG-004|test|pasted-image-survives-hold] keeps its bytes while open, and lets them go when it closes", () => {
    const sending: WorkspaceState = {
      ...initialWorkspace,
      outbox: { s: [sent([image("a")])] },
    }
    const open = viewed(sending, "a")
    expect(open.chatDetails.view?.kind).toBe("image")
    expect(releasedImageUrls(sending, open)).toEqual([])
    const held = { ...open, outbox: {} }
    expect(releasedImageUrls(open, held)).toEqual([])
    expect(releasedImageUrls(held, closeView(held))).toEqual(["a"])
  })

  it("[CHATIMG-004|test|stale-tile-refused] does not open bytes nothing names any more", () => {
    const sending: WorkspaceState = {
      ...initialWorkspace,
      outbox: { s: [sent([image("a")])] },
    }
    const held = { ...sending, outbox: {} }
    expect(viewed(held, "a")).toBe(held)
    expect(
      openView(held, {
        kind: "image",
        sessionId: "s",
        image: {
          kind: "held",
          name: "PNG image, 1 B",
          fileName: "image.png",
          image: { digest: `sha256:${"a".repeat(64)}`, mediaType: "image/png", size: 1 },
        },
      }).chatDetails.view?.kind,
    ).toBe("image")
  })
})
