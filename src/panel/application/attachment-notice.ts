import {
  declaredMediaType,
  isImageFile,
  MAX_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENTS,
  uploadFailureSummary,
  worthRetrying,
  type UploadFailure,
} from "../../conversation"

const MIB = 1024 * 1024

export type NoticedFile = {
  placementId: string
  name: string
  image: boolean
  linked: boolean
  upload:
    | { status: "not-started" | "uploading" | "stored" }
    | {
        status: "failed"
        reason: UploadFailure
      }
}

export type AttachmentRefusal =
  | { reason: "reading-files" }
  | { reason: "reading-folder" }
  | { reason: "sending-while-reading" }
  | { reason: "too-many-selections" }
  | { reason: "too-many-files" }
  | {
      reason: "file-too-large"
      files: readonly { name: string; type: string }[]
    }
  | { reason: "draft-too-large" }
  | { reason: "window-budget"; maxMiB: number; draftsHoldFiles: boolean }
  | { reason: "file-not-ready-yet"; name: string | null }
  | { reason: "file-not-readable"; name: string | null }
  | { reason: "images-not-supported" }
  | { reason: "conversation-closed" }
  | { reason: "empty-folder" }
  | { reason: "folder-too-large" }
  | { reason: "unreadable-folder" }
  | { reason: "unreadable-files" }
  | { reason: "unreadable-image-url" }
  | { reason: "picker-unavailable" }
  | { reason: "file-not-nameable"; name: string | null }
  | { reason: "file-unreadable"; name: string | null }
  | { reason: "file-not-linkable"; name: string }
  | { reason: "file-not-a-file"; name: string | null }
  | { reason: "file-unresponsive"; name: string | null }
  | { reason: "file-must-be-chosen-again" }

export type AttachmentNoticeAction =
  { kind: "retry-uploads"; files: readonly string[] } | { kind: "choose-files" }

export type AttachmentNotice = {
  kind: "draft-files" | "refusal"
  title: string
  description: string
  action: AttachmentNoticeAction | null
}

export function windowBudgetMessage(maxMiB: number, draftsHoldFiles: boolean): string {
  return draftsHoldFiles
    ? `Attachments can use up to ${maxMiB} MiB across conversations. Remove files or close a conversation first.`
    : `Attachments can use up to ${maxMiB} MiB across conversations, and messages still being sent are using it. Try again once they have gone, or close a conversation.`
}

function subject(files: readonly { name: string }[]): string {
  const [only] = files
  return files.length === 1 && only ? `${only.name} is` : `${files.length} files are`
}

export function refusalNotice(
  refusal: AttachmentRefusal,
  canChoosePaths: boolean,
): AttachmentNotice {
  const say = (
    title: string,
    description: string,
    action: AttachmentNoticeAction | null = null,
  ): AttachmentNotice => ({ kind: "refusal", title, description, action })
  switch (refusal.reason) {
    case "reading-files":
      return say(
        "Still reading files",
        "Wait for the files already here to finish, then attach the rest.",
      )
    case "reading-folder":
      return say(
        "Still reading a folder",
        "Wait for the dropped folder to finish, then attach more.",
      )
    case "too-many-selections":
      return say(
        "Too many selections",
        "Wait for the file drops already in progress to finish, then try again.",
      )
    case "sending-while-reading":
      return say("Attachments still loading", "Send again once they have finished.")
    case "too-many-files":
      return say(
        "Too many files",
        `A draft holds up to ${MAX_DRAFT_ATTACHMENTS} files at a time. Attach fewer, or send what is here first.`,
      )
    case "file-too-large": {
      const overSized =
        refusal.files.length === 1 ? "File is too large" : "Files are too large"
      const anyLinkable =
        canChoosePaths &&
        refusal.files.some(
          (file) => !isImageFile(declaredMediaType(file.name, file.type)),
        )
      return say(
        overSized,
        anyLinkable
          ? `${subject(refusal.files)} over ${MAX_ATTACHMENT_BYTES / MIB} MiB, which is as much as a drop can carry. Choose it with + instead and Nessa will tell the agent where it is, whatever it weighs.`
          : `${subject(refusal.files)} over ${MAX_ATTACHMENT_BYTES / MIB} MiB, the most one image can weigh.`,
        anyLinkable ? { kind: "choose-files" } : null,
      )
    }
    case "draft-too-large":
      return say(
        "Draft is too large",
        `One draft carries up to ${MAX_DRAFT_ATTACHMENT_BYTES / MIB} MiB of files. Remove some, or send what is here first.`,
      )
    case "window-budget":
      return say(
        "No room for more files",
        windowBudgetMessage(refusal.maxMiB, refusal.draftsHoldFiles),
      )
    case "file-not-ready-yet":
      return say(
        "Still getting the file ready",
        `${named(refusal.name)} is being fetched from where it is stored. Attach it again in a moment.`,
        { kind: "choose-files" },
      )
    case "file-not-readable":
      return say(
        "File is not on this Mac",
        `${named(refusal.name)} is stored in the cloud and has not been downloaded. Open it once in Finder, then attach it.`,
        { kind: "choose-files" },
      )
    case "images-not-supported":
      return say(
        "Images not supported",
        "This agent's model doesn't take images, so it wasn't attached. Send it to an agent that does, or attach something else.",
      )
    case "conversation-closed":
      return say(
        "That conversation was closed",
        "The files were ready, but the draft they were for is gone. Attach them to this one to send them.",
        { kind: "choose-files" },
      )
    case "empty-folder":
      return say("Folder has no files", "There is nothing in it to attach.")
    case "folder-too-large":
      return say(
        "Folder is too big to read",
        `A draft holds up to ${MAX_DRAFT_ATTACHMENTS} files, and a folder is read up to 1,000 entries in.`,
      )
    case "unreadable-folder":
      return say("Folder could not be read", "Choose the files inside it instead.", {
        kind: "choose-files",
      })
    case "unreadable-files":
      return say("Files could not be attached", "Choose them again.", {
        kind: "choose-files",
      })
    case "unreadable-image-url":
      return say(
        "Image could not be loaded",
        "Save the image first, then drop the file here.",
      )
    case "picker-unavailable":
      return say("The file picker did not open", "Try choosing files again.", {
        kind: "choose-files",
      })
    case "file-not-nameable":
      return say(
        "File could not be attached",
        `${named(refusal.name)} is named in characters Nessa cannot pass on to the agent. Rename it, then choose it again.`,
        { kind: "choose-files" },
      )
    case "file-unreadable":
      return say(
        "File could not be attached",
        `${named(refusal.name)} could not be read just now. Choose it again.`,
        { kind: "choose-files" },
      )
    case "file-not-linkable":
      return say(
        "File can't be sent from there",
        `"${refusal.name}" is in a folder Nessa cannot describe to the agent — a name that is only dots, or one with a control character in it. Move it somewhere else and choose it again.`,
        { kind: "choose-files" },
      )
    case "file-not-a-file":
      return say(
        "That is not a file",
        `${named(refusal.name)} is a folder or a package rather than a file. Choose a file inside it.`,
        { kind: "choose-files" },
      )
    case "file-unresponsive":
      return say(
        "File did not respond",
        `${named(refusal.name)} is somewhere that did not answer — a disconnected drive or a network share. Reconnect it, or choose a file somewhere else.`,
        { kind: "choose-files" },
      )
    case "file-must-be-chosen-again":
      return say(
        "Choose the file again",
        "Nessa no longer has permission to read that file. Choosing it again is all it needs.",
        { kind: "choose-files" },
      )
  }
}

function named(name: string | null): string {
  return name === null ? "One of the files chosen" : `"${name}"`
}

export const hostRefusals = [
  "picker-unavailable",
  "path-not-text",
  "path-names-no-file",
  "size-unreadable",
  "not-a-regular-file",
  "filesystem-stalled",
  "file-unreadable",
  "file-too-large",
  "ticket-unavailable",
  "ticket-unknown",
  "ticket-already-used",
  "ticket-expired",
  "file-not-readable",
  "file-not-ready-yet",
  "folder-empty",
  "folder-too-large",
  "folder-unreadable",
] as const

export function pickerRefusal(error: unknown): AttachmentRefusal {
  const answer =
    error && typeof error === "object" ? (error as Record<string, unknown>) : {}
  const name = typeof answer.shown === "string" ? answer.shown : null
  switch (answer.reason) {
    case "path-not-text":
      return { reason: "file-not-nameable", name }
    case "path-names-no-file":
    case "size-unreadable":
    case "file-unreadable":
      return { reason: "file-unreadable", name }
    case "not-a-regular-file":
      return { reason: "file-not-a-file", name }
    case "filesystem-stalled":
      return { reason: "file-unresponsive", name }
    case "ticket-unavailable":
    case "ticket-unknown":
    case "ticket-already-used":
    case "ticket-expired":
      return { reason: "file-must-be-chosen-again" }
    case "file-not-ready-yet":
      return { reason: "file-not-ready-yet", name }
    case "file-not-readable":
      return { reason: "file-not-readable", name }
    case "folder-empty":
      return { reason: "empty-folder" }
    case "folder-too-large":
      return { reason: "folder-too-large" }
    case "folder-unreadable":
      return { reason: "unreadable-folder" }
    case "file-too-large":
      return {
        reason: "file-too-large",
        files: name === null ? [] : [{ name, type: "" }],
      }
    default:
      return { reason: "picker-unavailable" }
  }
}

export type DroppedFileRejection = {
  file: { name: string; type: string }
  reason: "type" | "size" | "count" | "folder"
}

export function droppedFilesRefusal(
  rejections: readonly DroppedFileRejection[],
): AttachmentRefusal | null {
  const named = (reason: DroppedFileRejection["reason"]) =>
    rejections.filter((rejection) => rejection.reason === reason)
  const tooLarge = named("size")
  if (tooLarge.length > 0)
    return {
      reason: "file-too-large",
      files: tooLarge.map((rejection) => ({
        name: rejection.file.name,
        type: rejection.file.type,
      })),
    }
  if (named("count").length > 0) return { reason: "too-many-files" }
  if (named("folder").length > 0) return { reason: "empty-folder" }
  return null
}

function draftFilesNotice(
  files: readonly NoticedFile[],
  imageInput: boolean | undefined,
  canChoosePaths: boolean,
): AttachmentNotice | null {
  const failed = files.flatMap((file) =>
    file.upload.status === "failed"
      ? [{ placementId: file.placementId, reason: file.upload.reason }]
      : [],
  )
  const [first] = failed
  if (first) {
    const retry = failed
      .filter((file) => worthRetrying(file.reason))
      .map((file) => file.placementId)
    return {
      kind: "draft-files",
      title:
        failed.length === 1
          ? "Image didn't upload"
          : `${failed.length} images didn't upload`,
      description: uploadFailureSummary(first.reason),
      action: retry.length > 0 ? { kind: "retry-uploads", files: retry } : null,
    }
  }
  if (files.some((file) => !file.image && !file.linked))
    return canChoosePaths
      ? {
          kind: "draft-files",
          title: "File can't be sent",
          description:
            "Pasted files have no path. Drop the file on Nessa, or pick it with +.",
          action: { kind: "choose-files" },
        }
      : {
          kind: "draft-files",
          title: "File can't be sent",
          description: "Browsers hide file paths. Send this one from the Nessa app.",
          action: null,
        }
  if (files.some((file) => file.image) && imageInput === false)
    return {
      kind: "draft-files",
      title: "Images not supported",
      description: "This agent doesn't take images.",
      action: null,
    }
  return null
}

export function attachmentNotices(input: {
  refusal: AttachmentRefusal | null
  files: readonly NoticedFile[]
  imageInput: boolean | undefined
  canChoosePaths: boolean
}): AttachmentNotice[] {
  const draft = draftFilesNotice(input.files, input.imageInput, input.canChoosePaths)
  return [
    ...(draft ? [draft] : []),
    ...(input.refusal ? [refusalNotice(input.refusal, input.canChoosePaths)] : []),
  ]
}
