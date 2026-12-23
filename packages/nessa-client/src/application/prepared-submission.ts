import { issueExecutionTarget, type ExecutionTarget } from "../domain/execution-target.js"
import { bounds, ProductMethod } from "../generated/product.js"
import type {
  ConversationArtifactReference,
  ConversationExpectedSelection,
  ConversationReceipt,
  ImageAttachment,
  LinkedFile,
  UploadedFileAttachment,
} from "../generated/product.js"
import {
  imageAttachmentsProblem,
  linkedFilesProblem,
  uploadedFilesProblem,
} from "../protocol/attachment-validate.js"
import { validOwnerAskId } from "../protocol/conversation-validate.js"
import { fitsProductShape } from "../protocol/product-shape.js"
import { boundedText, validConversationId } from "./command-arguments.js"

const utf8 = new TextEncoder()

export type ConversationSubmission = Readonly<ConversationReceipt> & {
  readonly conversationId: string
  readonly target: ExecutionTarget
  readonly requestId: string
}

export type SubmissionInput = {
  readonly expectedAskId?: string
  readonly returnsAsk?: true
  readonly followUpOf?: string
  readonly voiceGrantId?: string
  readonly expectedSelection?: Readonly<ConversationExpectedSelection>
  readonly conversationId: string
  readonly executionId: string
  readonly requestId: string
  readonly mode: "queued" | "steering"
  readonly text: string
  readonly attachments?: readonly ImageAttachment[]
  readonly files?: readonly LinkedFile[]
  readonly uploads?: readonly UploadedFileAttachment[]
  readonly spoken?: boolean
  readonly artifact?: ConversationArtifactReference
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
  const { conversationId, text, mode } = input
  const attachments = input.attachments ?? []
  const linked = input.files ?? []
  const inputUploads = input.uploads ?? []
  validConversationId(conversationId)
  if (mode !== "queued" && mode !== "steering")
    throw new TypeError("Invalid submission mode")
  const executionId = boundedText(input.executionId, "Execution ID", 256)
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
    boundedText(text, "Message", 8192)
  else if (typeof text !== "string" || utf8.encode(text).byteLength > 8192)
    throw new TypeError("Message must contain at most 8192 UTF-8 bytes")
  const expectedAskId = input.expectedAskId
  if (expectedAskId !== undefined && !validOwnerAskId(expectedAskId))
    throw new TypeError("Invalid expected ask ID")
  if (
    input.returnsAsk !== undefined &&
    (input.returnsAsk !== true || expectedAskId === undefined)
  )
    throw new TypeError("Only an answer to an expected ask can send it back")
  const followUpOf = input.followUpOf
  if (
    followUpOf !== undefined &&
    (!validOwnerAskId(followUpOf) || expectedAskId !== undefined)
  )
    throw new TypeError("Invalid follow-up ask ID")
  const expectedSelection = input.expectedSelection
  const expected =
    expectedSelection === undefined ? undefined : Object.freeze({ ...expectedSelection })
  if (expected && !fitsProductShape(expected, "ConversationExpectedSelection"))
    throw new TypeError("Invalid expected conversation selection")
  const prepared = Object.freeze({
    ...(expectedAskId === undefined ? {} : { expectedAskId }),
    ...(input.returnsAsk === true ? { returnsAsk: true as const } : {}),
    ...(followUpOf === undefined ? {} : { followUpOf }),
    ...(input.voiceGrantId === undefined ? {} : { voiceGrantId: input.voiceGrantId }),
    ...(expected ? { expectedSelection: expected } : {}),
    conversationId,
    executionId,
    requestId,
    mode,
    text,
    attachments: Object.freeze(images),
    files: Object.freeze(files),
    uploads: Object.freeze(uploads),
    ...(input.spoken === true ? { spoken: true } : {}),
    ...(input.artifact ? { artifact: Object.freeze({ ...input.artifact }) } : {}),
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
      mode === "steering"
        ? ProductMethod.ConversationSteer
        : ProductMethod.ConversationSend,
    params: { ...message, ...(uploads.length ? { uploads } : {}) },
  }
}

export const submissionReceipt = (
  prepared: PreparedSubmission,
  receipt: ConversationReceipt,
): ConversationSubmission =>
  Object.freeze({
    ...receipt,
    conversationId: prepared.conversationId,
    requestId: prepared.requestId,
    target: prepared.target,
  })
