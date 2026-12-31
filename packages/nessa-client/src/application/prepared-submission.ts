import { issueExecutionTarget, type ExecutionTarget } from "../domain/execution-target.js"
import { bounds, ProductMethod } from "../generated/product.js"
import type {
  SessionArtifactReference,
  SessionScreen,
  SessionViewPress,
  SessionExpectedSelection,
  SessionReceipt,
  ImageAttachment,
  LinkedFile,
  UploadedFileAttachment,
} from "../generated/product.js"
import {
  imageAttachmentsProblem,
  linkedFilesProblem,
  messageTextFits,
  uploadedFilesProblem,
} from "../protocol/attachment-validate.js"
import { earlyShapes } from "../generated/early-shapes.js"
import { validOwnerAskId } from "../protocol/conversation-validate.js"
import { fitsShape } from "../protocol/product-shape.js"
import { boundedText, validConversationId } from "./command-arguments.js"

export type ConversationSubmission = Readonly<SessionReceipt> & {
  readonly sessionId: string
  readonly target: ExecutionTarget
  readonly requestId: string
}

export type SubmissionInput = {
  readonly ifAskId?: string
  readonly returnsAsk?: true
  readonly followUpOf?: string
  readonly voiceGrantId?: string
  readonly ifSelection?: Readonly<SessionExpectedSelection>
  readonly sessionId: string
  readonly turnId: string
  readonly requestId: string
  readonly mode: "queued" | "steering"
  readonly text: string
  readonly attachments?: readonly ImageAttachment[]
  readonly files?: readonly LinkedFile[]
  readonly uploads?: readonly UploadedFileAttachment[]
  readonly spoken?: boolean
  readonly artifact?: SessionArtifactReference
  readonly press?: SessionViewPress
  readonly screen?: SessionScreen
}
declare const preparedSubmission: unique symbol
export type PreparedSubmission = Omit<
  SubmissionInput,
  "attachments" | "files" | "uploads"
> & {
  readonly attachments: readonly Readonly<ImageAttachment>[]
  readonly files: readonly Readonly<LinkedFile>[]
  readonly uploads: readonly Readonly<UploadedFileAttachment>[]
  readonly target: ExecutionTarget
  readonly [preparedSubmission]: true
}
const preparedValues = new WeakSet<PreparedSubmission>()

export function prepareSubmission(input: SubmissionInput): PreparedSubmission {
  const { sessionId: conversationId, text, mode } = input
  const attachments = input.attachments ?? []
  const linked = input.files ?? []
  const inputUploads = input.uploads ?? []
  validConversationId(conversationId)
  if (mode !== "queued" && mode !== "steering")
    throw new TypeError("Invalid submission mode")
  const executionId = boundedText(input.turnId, "Execution ID", 256)
  const requestId = boundedText(input.requestId, "Request ID", 256)
  const imageCount = Array.isArray(attachments) ? attachments.length : NaN
  const fileCount = Array.isArray(linked) ? linked.length : NaN
  if (
    !Number.isSafeInteger(imageCount) ||
    imageCount < 0 ||
    imageCount > bounds.maxMessageImages
  )
    throw new TypeError("Invalid message attachments: too many images or not a list")
  if (
    !Number.isSafeInteger(fileCount) ||
    fileCount < 0 ||
    fileCount > bounds.maxMessageFiles
  )
    throw new TypeError("Invalid message files: too many files or not a list")
  if (
    !Array.isArray(inputUploads) ||
    inputUploads.length + fileCount > bounds.maxMessageFiles
  )
    throw new TypeError("Invalid message uploads: too many files")
  const uploads: Readonly<UploadedFileAttachment>[] = []
  for (let index = 0; index < inputUploads.length; index++) {
    const item = inputUploads[index]
    uploads.push(
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.freeze({ ...item })
        : item,
    )
  }
  const uploadProblem = uploadedFilesProblem(uploads)
  if (uploadProblem) throw new TypeError(`Invalid message uploads: ${uploadProblem}`)
  const images: Readonly<ImageAttachment>[] = []
  const files: Readonly<LinkedFile>[] = []
  for (let index = 0; index < imageCount; index++) {
    const item = attachments[index]
    images.push(
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.freeze({ ...item })
        : item,
    )
  }
  for (let index = 0; index < fileCount; index++) {
    const item = linked[index]
    files.push(
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.freeze({ ...item })
        : item,
    )
  }
  const problem = imageAttachmentsProblem(images)
  if (problem) throw new TypeError(`Invalid message attachments: ${problem}`)
  const filesProblem = linkedFilesProblem(files)
  if (filesProblem) throw new TypeError(`Invalid message files: ${filesProblem}`)
  if (images.length === 0 && files.length === 0 && uploads.length === 0)
    boundedText(text, "Message", bounds.maxMessageTextBytes)
  const quote = input.artifact?.quote
  const carried = [
    ...(typeof quote === "string" ? [quote] : []),
    ...files.map(({ path }) => path),
    ...uploads.flatMap(({ name, mediaType }) => [name, mediaType]),
  ]
  if (typeof text !== "string" || !messageTextFits(text, carried))
    throw new TypeError(
      `Message must contain at most ${bounds.maxMessageTextBytes} UTF-8 bytes, and at most ${bounds.maxMessageJsonBytes} written as JSON`,
    )
  const ifAskId = input.ifAskId
  if (ifAskId !== undefined && !validOwnerAskId(ifAskId))
    throw new TypeError("Invalid expected ask ID")
  if (
    input.returnsAsk !== undefined &&
    (input.returnsAsk !== true || ifAskId === undefined)
  )
    throw new TypeError("Only an answer to an expected ask can send it back")
  const followUpOf = input.followUpOf
  if (followUpOf !== undefined && (!validOwnerAskId(followUpOf) || ifAskId !== undefined))
    throw new TypeError("Invalid follow-up ask ID")
  const ifSelection = input.ifSelection
  const expected =
    ifSelection === undefined ? undefined : Object.freeze({ ...ifSelection })
  if (expected && !fitsShape(expected, earlyShapes.SessionExpectedSelection))
    throw new TypeError("Invalid expected conversation selection")
  const press = input.press && Object.freeze({ ...input.press })
  if (press && !fitsShape(press, earlyShapes.SessionViewPress))
    throw new TypeError("Invalid view press")
  if (press && (mode === "steering" || images.length + files.length + uploads.length > 0))
    throw new TypeError("A view press is a queued message with only its answer")
  const screen = input.screen && Object.freeze({ ...input.screen })
  if (screen && mode === "steering")
    throw new TypeError("Only a queued message says where it was asked from")
  const prepared = Object.freeze({
    ...(ifAskId === undefined ? {} : { ifAskId }),
    ...(input.returnsAsk === true ? { returnsAsk: true as const } : {}),
    ...(followUpOf === undefined ? {} : { followUpOf }),
    ...(input.voiceGrantId === undefined ? {} : { voiceGrantId: input.voiceGrantId }),
    ...(expected ? { ifSelection: expected } : {}),
    sessionId: conversationId,
    turnId: executionId,
    requestId,
    mode,
    text,
    attachments: Object.freeze(images),
    files: Object.freeze(files),
    uploads: Object.freeze(uploads),
    ...(input.spoken === true ? { spoken: true } : {}),
    ...(input.artifact ? { artifact: Object.freeze({ ...input.artifact }) } : {}),
    ...(press ? { press } : {}),
    ...(screen ? { screen } : {}),
    target: issueExecutionTarget(conversationId, executionId),
  }) as PreparedSubmission
  preparedValues.add(prepared)
  return prepared
}

export function preparedSubmissionFields(
  prepared: PreparedSubmission,
): PreparedSubmission {
  if (!preparedValues.has(prepared))
    throw new TypeError("Use an original prepared submission")
  return prepared
}

export function submissionCall(prepared: PreparedSubmission) {
  const {
    mode,
    target: _target,
    uploads,
    ...message
  } = preparedSubmissionFields(prepared)
  return {
    method:
      mode === "steering" ? ProductMethod.SessionsSteer : ProductMethod.SessionsSend,
    params: { ...message, ...(uploads.length ? { uploads } : {}) },
  }
}

export const submissionReceipt = (
  prepared: PreparedSubmission,
  receipt: SessionReceipt,
): ConversationSubmission =>
  Object.freeze({
    ...receipt,
    sessionId: prepared.sessionId,
    requestId: prepared.requestId,
    target: prepared.target,
  })
