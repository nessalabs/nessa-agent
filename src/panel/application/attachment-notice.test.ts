import { describe, expect, it, vi } from "vitest"

vi.mock("../../conversation", () => import("../../conversation/testing"))

import {
  MAX_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENTS,
  uploadFailureSummary,
} from "../../conversation/testing"
import {
  attachmentNotices,
  droppedFilesRefusal,
  hostRefusals,
  pickerRefusal,
  refusalNotice,
  windowBudgetMessage,
  type AttachmentRefusal,
  type NoticedFile,
} from "./attachment-notice"

const stored: NoticedFile = {
  placementId: "a",
  name: "a.png",
  image: true,
  linked: false,
  upload: { status: "stored" },
}

const failed = (id: string, reason: "unavailable" | "too-large"): NoticedFile => ({
  placementId: id,
  name: `${id}.heic`,
  image: true,
  linked: false,
  upload: { status: "failed", reason },
})

const draft = (
  files: readonly NoticedFile[],
  imageInput: boolean | undefined = true,
  canChoosePaths = true,
) => attachmentNotices({ refusal: null, files, imageInput, canChoosePaths })

describe("what the composer says about a draft's files", () => {
  it("says nothing when there is nothing to say", () => {
    expect(draft([], false)).toEqual([])
    expect(draft([stored])).toEqual([])
    expect(draft([stored], undefined)).toEqual([])
    expect(draft([{ ...stored, upload: { status: "uploading" } }])).toEqual([])
  })

  it("says a failed upload briefly, and offers the retry only where it can help", () => {
    expect(draft([stored, failed("b", "unavailable")])).toEqual([
      {
        kind: "draft-files",
        title: "Image didn't upload",
        description: uploadFailureSummary("unavailable"),
        action: { kind: "retry-uploads", files: ["b"] },
      },
    ])
    expect(draft([failed("b", "too-large")])).toEqual([
      {
        kind: "draft-files",
        title: "Image didn't upload",
        description: uploadFailureSummary("too-large"),
        action: null,
      },
    ])
    expect(draft([failed("b", "too-large"), failed("c", "unavailable")])).toEqual([
      {
        kind: "draft-files",
        title: "2 images didn't upload",
        description: uploadFailureSummary("too-large"),
        action: { kind: "retry-uploads", files: ["c"] },
      },
    ])
    expect(uploadFailureSummary("unavailable").length).toBeLessThan(40)
  })

  it("says briefly that a file cannot be sent, or that the agent takes no images", () => {
    expect(
      draft([
        {
          placementId: "n",
          name: "notes.pdf",
          image: false,
          linked: false,
          upload: { status: "not-started" },
        },
      ]),
    ).toEqual([
      {
        kind: "draft-files",
        title: "File can't be sent",
        description:
          "Pasted files have no path. Drop the file on Nessa, or pick it with +.",
        action: { kind: "choose-files" },
      },
    ])
    const inBrowser = draft(
      [
        {
          placementId: "n",
          name: "notes.pdf",
          image: false,
          linked: false,
          upload: { status: "not-started" },
        },
      ],
      true,
      false,
    )
    expect(inBrowser[0]?.action).toBeNull()
    expect(inBrowser[0]?.description).toContain("Nessa app")
    expect(inBrowser[0]?.description).not.toMatch(/\+/)
    expect(
      draft([
        {
          placementId: "n",
          name: "notes.pdf",
          image: false,
          linked: true,
          upload: { status: "not-started" },
        },
      ]),
    ).toEqual([])
    expect(
      draft(
        [
          {
            placementId: "n",
            name: "notes.pdf",
            image: false,
            linked: true,
            upload: { status: "not-started" },
          },
        ],
        false,
      ),
    ).toEqual([])
    expect(draft([stored], false)).toEqual([
      {
        kind: "draft-files",
        title: "Images not supported",
        description: "This agent doesn't take images.",
        action: null,
      },
    ])
  })

  it("never says more than one thing about the draft at a time", () => {
    const notices = draft(
      [failed("b", "unavailable"), { ...stored, image: false }],
      false,
    )
    expect(notices).toHaveLength(1)
    expect(notices[0]?.title).toBe("Image didn't upload")
  })
})

describe("a refusal and the draft's files at the same time", () => {
  const refusal: AttachmentRefusal = {
    reason: "file-too-large",
    files: [{ name: "holiday.mp4", type: "video/mp4" }],
  }

  it("says both, and neither can take the other off the screen", () => {
    const notices = attachmentNotices({
      refusal,
      files: [stored, failed("b", "unavailable")],
      imageInput: true,
      canChoosePaths: true,
    })
    expect(notices.map((notice) => notice.kind)).toEqual(["draft-files", "refusal"])
    expect(notices[0]).toEqual({
      kind: "draft-files",
      title: "Image didn't upload",
      description: uploadFailureSummary("unavailable"),
      action: { kind: "retry-uploads", files: ["b"] },
    })
    expect(notices[1]).toEqual(refusalNotice(refusal, true))
    expect(notices[0]).toEqual(draft([stored, failed("b", "unavailable")])[0])
  })

  it("says the refusal on its own when the draft has nothing wrong with it", () => {
    expect(
      attachmentNotices({
        refusal,
        files: [stored],
        imageInput: true,
        canChoosePaths: true,
      }),
    ).toEqual([refusalNotice(refusal, true)])
  })

  it("puts the refusal last, nearest the composer, wherever it appears", () => {
    for (const files of [
      [stored],
      [failed("b", "unavailable")],
      [{ ...stored, image: false }],
    ])
      expect(
        attachmentNotices({ refusal, files, imageInput: true, canChoosePaths: true }).at(
          -1,
        ),
      ).toEqual(refusalNotice(refusal, true))
  })
})

describe("why something was not attached", () => {
  const bound = `${MAX_ATTACHMENT_BYTES / (1024 * 1024)} MiB`

  it("sends an oversized file to the route that does not carry its bytes", () => {
    const one = refusalNotice(
      {
        reason: "file-too-large",
        files: [{ name: "holiday.mp4", type: "video/mp4" }],
      },
      true,
    )
    expect(one.title).toBe("File is too large")
    expect(one.description).toContain(`holiday.mp4 is over ${bound}`)
    expect(one.description).toMatch(/choose it with \+/i)
    expect(one.action).toEqual({ kind: "choose-files" })
    const several = refusalNotice(
      {
        reason: "file-too-large",
        files: [
          { name: "a.mp4", type: "video/mp4" },
          { name: "b.mp4", type: "video/mp4" },
          { name: "c.mp4", type: "video/mp4" },
        ],
      },
      true,
    )
    expect(several.title).toBe("Files are too large")
    expect(several.description).toContain(`3 files are over ${bound}`)
    expect(several.action).toEqual({ kind: "choose-files" })
  })

  it("offers nothing in a browser, where the picker it would name is a loop", () => {
    const dropped: AttachmentRefusal = {
      reason: "file-too-large",
      files: [{ name: "holiday.mp4", type: "video/mp4" }],
    }
    expect(refusalNotice(dropped, true).action).toEqual({ kind: "choose-files" })
    const inBrowser = refusalNotice(dropped, false)
    expect(inBrowser.action).toBeNull()
    expect(inBrowser.description).not.toMatch(/choos|select|pick/i)
    expect(refusalNotice({ reason: "unreadable-files" }, false).action).toEqual({
      kind: "choose-files",
    })
  })

  it("judges the route the way the picker will, not the way a name reads", () => {
    const scan = refusalNotice(
      {
        reason: "file-too-large",
        files: [{ name: "scan.jp2", type: "image/jp2" }],
      },
      true,
    )
    expect(scan.action).toBeNull()
    expect(scan.description).not.toMatch(/choos|select|pick/i)

    const raw = refusalNotice(
      {
        reason: "file-too-large",
        files: [{ name: "holiday.cr3", type: "" }],
      },
      true,
    )
    expect(raw.action).toBeNull()

    for (const type of ["video/mp4", ""])
      expect(
        refusalNotice(
          {
            reason: "file-too-large",
            files: [{ name: "holiday.mp4", type }],
          },
          true,
        ).action,
      ).toEqual({ kind: "choose-files" })
  })

  it("offers no route for an oversized image, because every route weighs it", () => {
    const image = refusalNotice(
      {
        reason: "file-too-large",
        files: [{ name: "holiday.heic", type: "image/heic" }],
      },
      true,
    )
    expect(image.description).toBe(
      `holiday.heic is over ${bound}, the most one image can weigh.`,
    )
    expect(image.action).toBeNull()
    expect(image.description).not.toMatch(/\+|choos|select|pick/i)
    const mixed = refusalNotice(
      {
        reason: "file-too-large",
        files: [
          { name: "holiday.heic", type: "image/heic" },
          { name: "holiday.mp4", type: "video/mp4" },
        ],
      },
      true,
    )
    expect(mixed.action).toEqual({ kind: "choose-files" })
  })

  it("offers the picker for exactly the files that could not be read", () => {
    expect(refusalNotice({ reason: "unreadable-files" }, true).action).toEqual({
      kind: "choose-files",
    })
    expect(refusalNotice({ reason: "unreadable-folder" }, true).action).toEqual({
      kind: "choose-files",
    })
  })

  it("answers every reason that can cross the seam, and never with the wrong one", () => {
    const pickerDidNotOpen = refusalNotice({ reason: "picker-unavailable" }, true)
    const nothingToPress = ["folder-empty", "folder-too-large"]
    for (const reason of hostRefusals) {
      const refusal = pickerRefusal({ reason, shown: "thing.key", detail: null })
      const notice = refusalNotice(refusal, true)
      expect(notice.description.length).toBeGreaterThan(0)
      expect(notice.action, reason).toEqual(
        nothingToPress.includes(reason) ? null : { kind: "choose-files" },
      )
      if (reason === "picker-unavailable") continue
      expect([reason, notice.title]).not.toEqual([reason, pickerDidNotOpen.title])
    }

    const ticketed = [
      "ticket-unavailable",
      "ticket-unknown",
      "ticket-already-used",
      "ticket-expired",
    ] as const
    const answers = ticketed.map((reason) =>
      pickerRefusal({ reason, shown: null, detail: null }),
    )
    expect(new Set(answers.map((answer) => answer.reason)).size).toBe(1)
    for (const answer of answers) expect(JSON.stringify(answer)).not.toContain("thing")

    for (const other of [new Error("no such command"), "boom", null, {}, { reason: "x" }])
      expect(pickerRefusal(other)).toEqual({ reason: "picker-unavailable" })
  })

  it("says why the host would not hand a chosen file over, in this composer's words", () => {
    expect(pickerRefusal({ reason: "path-not-text", shown: "rep?rt.pdf" })).toEqual({
      reason: "file-not-nameable",
      name: "rep?rt.pdf",
    })
    expect(pickerRefusal({ reason: "size-unreadable", shown: "gone.pdf" })).toEqual({
      reason: "file-unreadable",
      name: "gone.pdf",
    })
    expect(pickerRefusal({ reason: "path-names-no-file", shown: null })).toEqual({
      reason: "file-unreadable",
      name: null,
    })
    expect(pickerRefusal({ reason: "picker-unavailable" })).toEqual({
      reason: "picker-unavailable",
    })

    for (const other of [new Error("no such command"), "boom", null, undefined, {}])
      expect(pickerRefusal(other)).toEqual({ reason: "picker-unavailable" })

    expect(
      refusalNotice({ reason: "file-not-nameable", name: null }, true).description,
    ).toContain("One of the files chosen")
    expect(
      refusalNotice({ reason: "file-not-nameable", name: "rep?rt.pdf" }, true)
        .description,
    ).toContain(`"rep?rt.pdf"`)
    for (const refusal of [
      { reason: "picker-unavailable" },
      { reason: "file-not-nameable", name: null },
      { reason: "file-unreadable", name: "a.pdf" },
    ] as const)
      expect(refusalNotice(refusal, true).action).toEqual({ kind: "choose-files" })
  })

  it("quotes the bound each of the draft's three rules is about", () => {
    expect(refusalNotice({ reason: "too-many-files" }, true).description).toContain(
      `up to ${MAX_DRAFT_ATTACHMENTS} files`,
    )
    expect(refusalNotice({ reason: "draft-too-large" }, true).description).toContain(
      "128 MiB",
    )
    expect(
      refusalNotice({ reason: "file-too-large", files: [{ name: "x", type: "" }] }, true)
        .description,
    ).toContain(bound)
  })

  it("does not advise removing files that may not be there", () => {
    expect(refusalNotice({ reason: "too-many-files" }, true).description).not.toMatch(
      /remove/i,
    )
    const holding = refusalNotice(
      {
        reason: "window-budget",
        maxMiB: 256,
        draftsHoldFiles: true,
      },
      true,
    )
    expect(holding.description).toMatch(/256 MiB.*Remove files/)
    const empty = windowBudgetMessage(256, false)
    expect(empty).toMatch(/256 MiB.*messages still being sent/)
    expect(empty).not.toMatch(/Remove files/)
  })

  it("gives every refusal a title, a line, and no invented action", () => {
    const every: {
      [K in AttachmentRefusal["reason"]]: Extract<AttachmentRefusal, { reason: K }>
    } = {
      "reading-files": { reason: "reading-files" },
      "reading-folder": { reason: "reading-folder" },
      "sending-while-reading": { reason: "sending-while-reading" },
      "too-many-selections": { reason: "too-many-selections" },
      "too-many-files": { reason: "too-many-files" },
      "file-too-large": {
        reason: "file-too-large",
        files: [{ name: "x.mp4", type: "video/mp4" }],
      },
      "draft-too-large": { reason: "draft-too-large" },
      "window-budget": { reason: "window-budget", maxMiB: 256, draftsHoldFiles: false },
      "file-not-ready-yet": { reason: "file-not-ready-yet", name: "amica.pdf" },
      "file-not-readable": { reason: "file-not-readable", name: "amica.pdf" },
      "images-not-supported": { reason: "images-not-supported" },
      "conversation-closed": { reason: "conversation-closed" },
      "empty-folder": { reason: "empty-folder" },
      "folder-too-large": { reason: "folder-too-large" },
      "unreadable-folder": { reason: "unreadable-folder" },
      "unreadable-files": { reason: "unreadable-files" },
      "unreadable-image-url": { reason: "unreadable-image-url" },
      "picker-unavailable": { reason: "picker-unavailable" },
      "file-not-nameable": { reason: "file-not-nameable", name: "rep?rt.pdf" },
      "file-unreadable": { reason: "file-unreadable", name: "a.png" },
      "file-not-linkable": { reason: "file-not-linkable", name: "report.pdf" },
      "file-not-a-file": { reason: "file-not-a-file", name: "pipe" },
      "file-unresponsive": { reason: "file-unresponsive", name: "on-a-mount.pdf" },
      "file-must-be-chosen-again": { reason: "file-must-be-chosen-again" },
    }
    for (const refusal of Object.values(every) as AttachmentRefusal[]) {
      const notice = refusalNotice(refusal, true)
      expect(notice.kind, refusal.reason).toBe("refusal")
      expect(notice.title.length, refusal.reason).toBeGreaterThan(0)
      expect(notice.description.length, refusal.reason).toBeGreaterThan(0)
      expect(notice.action?.kind, refusal.reason).not.toBe("retry-uploads")
    }
  })
})

describe("what a drop was refused for", () => {
  const rejected = (
    name: string,
    reason: "type" | "size" | "count" | "folder",
    type = "",
  ) => ({ file: { name, type }, reason })

  it("answers a file's weight with its weight, naming the files", () => {
    expect(droppedFilesRefusal([rejected("holiday.mp4", "size", "video/mp4")])).toEqual({
      reason: "file-too-large",
      files: [{ name: "holiday.mp4", type: "video/mp4" }],
    })
  })

  it("ranks weight first when one drop broke more than one rule", () => {
    expect(
      droppedFilesRefusal([
        rejected("twenty-first.png", "count"),
        rejected("holiday.mp4", "size", "video/mp4"),
      ]),
    ).toEqual({
      reason: "file-too-large",
      files: [{ name: "holiday.mp4", type: "video/mp4" }],
    })
    expect(droppedFilesRefusal([rejected("twenty-first.png", "count")])).toEqual({
      reason: "too-many-files",
    })
    expect(droppedFilesRefusal([rejected("empty", "folder")])).toEqual({
      reason: "empty-folder",
    })
  })

  it("says nothing about a drop nothing was refused from, or refused only by kind", () => {
    expect(droppedFilesRefusal([])).toBeNull()
    expect(droppedFilesRefusal([rejected("notes.txt", "type")])).toBeNull()
  })
})
