import * as React from "react"
import { useStore } from "react-redux"
import {
  type AttachmentResource,
  declaredMediaType,
  isImageFile,
  linkablePath,
  linkedFile,
  MAX_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENTS,
  type FileAttachment,
  type useConversation,
} from "../../conversation"
import type { AppStore } from "../../store"
import {
  chooseAttachmentFiles,
  onAttachmentBatch,
  onAttachmentReadying,
  readAttachmentBytes,
  type ChosenFile,
  type PickerRequestId,
} from "../../host"
import { readDroppedImage } from "../adapters/dropped-image"
import {
  MAX_SESSION_ATTACHMENT_BYTES,
  type AttachmentResources,
} from "../adapters/attachment-resources"
import { pickerRefusal, type AttachmentRefusal } from "../application/attachment-notice"

const MIB = 1024 * 1024

const MAX_ACTIVE_DROP_BATCHES = 64

export type AttachmentDestination = Readonly<{
  store: AppStore
  conversationId: string
  resources: AttachmentResources
  attachFiles: (files: AttachmentResource[], conversationId: string) => void
}>

type AttachmentOperation = Readonly<{
  destination: AttachmentDestination
  files: { name: string; mimeType: string; previewUrl?: string }[]
  controller?: AbortController
  pickerRequestId?: PickerRequestId
}>

const warmPreview = () => void import("./attachment-preview")

export function useFileAttachments(
  chat: ReturnType<typeof useConversation>,
  resources: AttachmentResources,
) {
  const store = useStore() as AppStore
  const currentScope = React.useRef({ store, resources, attachFiles: chat.attachFiles })
  React.useLayoutEffect(() => {
    currentScope.current = { store, resources, attachFiles: chat.attachFiles }
  }, [chat.attachFiles, resources, store])
  const activeId = React.useRef(chat.active.id)
  React.useLayoutEffect(() => {
    activeId.current = chat.active.id
  }, [chat.active.id])
  const currentDestination = React.useCallback(
    (conversationId = activeId.current): AttachmentDestination => {
      const scope = currentScope.current
      return Object.freeze({ ...scope, conversationId })
    },
    [],
  )
  const destinationIsCurrent = React.useCallback(
    (destination: AttachmentDestination) =>
      destination.store === currentScope.current.store &&
      destination.resources === currentScope.current.resources,
    [],
  )
  const conversationsOf = (destination: AttachmentDestination) =>
    destination.store.getState().conversation.conversations
  const inputRef = React.useRef<HTMLInputElement>(null)
  const browserPicker = React.useRef<AttachmentOperation | null>(null)
  const operationsRef = React.useRef(new Set<AttachmentOperation>())
  const [operations, setOperations] = React.useState<ReadonlySet<AttachmentOperation>>(
    new Set(),
  )
  const [readying, setReadying] = React.useState<
    Map<string, { name: string; destination: AttachmentDestination }>
  >(new Map())
  const dropDestinations = React.useRef(new Map<string, AttachmentDestination>())
  const mounted = React.useRef(true)
  const [refused, setRefused] = React.useState<
    ReadonlyMap<
      string,
      { destination: AttachmentDestination; refusal: AttachmentRefusal }
    >
  >(new Map())
  const [viewed, setViewed] = React.useState<{
    destination: AttachmentDestination
    placementId: string
  } | null>(null)
  const refuse = React.useCallback(
    (
      refusal: AttachmentRefusal,
      target: AttachmentDestination | string = currentDestination(),
    ) => {
      const destination = typeof target === "string" ? currentDestination(target) : target
      if (
        !destinationIsCurrent(destination) ||
        !conversationsOf(destination).some(
          (conversation) => conversation.id === destination.conversationId,
        )
      )
        return
      setRefused((current) => {
        const next = new Map(current)
        next.set(destination.conversationId, { destination, refusal })
        return next
      })
    },
    [currentDestination, destinationIsCurrent],
  )
  React.useEffect(() => {
    const open = new Set(chat.conversations.map((conversation) => conversation.id))
    setRefused((current) => {
      const next = new Map(
        [...current].filter(
          ([id, entry]) =>
            entry.destination.store === store &&
            entry.destination.resources === resources &&
            open.has(id),
        ),
      )
      return next.size === current.size ? current : next
    })
  }, [chat.conversations, resources, store])
  React.useEffect(() => {
    const operations = operationsRef.current
    const drops = dropDestinations.current
    mounted.current = true
    return () => {
      mounted.current = false
      for (const operation of operations) operation.controller?.abort()
      operations.clear()
      browserPicker.current = null
      drops.clear()
    }
  }, [])
  const destinationForBatch = React.useCallback(
    (batch: string) =>
      [...operationsRef.current].find((operation) => operation.pickerRequestId === batch)
        ?.destination ?? dropDestinations.current.get(batch),
    [],
  )
  const consumeDropDestination = React.useCallback((batch: string) => {
    const destination = dropDestinations.current.get(batch)
    if (destination) dropDestinations.current.delete(batch)
    return destination
  }, [])
  React.useEffect(() => {
    let live = true
    const batch = onAttachmentBatch((named, gesture) => {
      if (!live) return
      const held = dropDestinations.current
      if (gesture === "picked" || held.has(named)) return
      if (held.size >= MAX_ACTIVE_DROP_BATCHES) {
        refuse({ reason: "too-many-selections" }, currentDestination())
        return
      }
      held.set(named, currentDestination())
    })
    const subscription = onAttachmentReadying(({ id, name, readying: waiting }) => {
      if (!live) return
      setReadying((current) => {
        const next = new Map(current)
        if (waiting) {
          const destination = destinationForBatch(id.split(":")[0] ?? "")
          if (!destination) return current
          next.set(id, { name, destination })
        } else next.delete(id)
        return next
      })
    })
    return () => {
      live = false
      void batch.then((stop) => stop())
      void subscription.then((stop) => stop())
    }
  }, [currentDestination, destinationForBatch, refuse])
  React.useEffect(() => {
    if (
      viewed &&
      (viewed.destination.store !== store ||
        viewed.destination.resources !== resources ||
        !chat.conversations.some(
          (conversation) =>
            conversation.id === viewed.destination.conversationId &&
            conversation.draft.some(
              (part) => part.type === "file" && part.placementId === viewed.placementId,
            ),
        ))
    )
      setViewed(null)
  }, [chat.conversations, resources, store, viewed])
  const anyFiles = chat.conversations.some((conversation) =>
    conversation.draft.some((part) => part.type === "file"),
  )
  React.useEffect(() => {
    if (anyFiles) warmPreview()
  }, [anyFiles])
  const files = chat.active.draft.filter(
    (part): part is FileAttachment => part.type === "file",
  )
  function refuseClosedConversation(destination: AttachmentDestination) {
    if (!destinationIsCurrent(destination)) return
    refuse({ reason: "conversation-closed" }, currentDestination(activeId.current))
  }
  const answerRefusal = (destination: AttachmentDestination) =>
    setRefused((current) => {
      const entry = current.get(destination.conversationId)
      if (
        entry?.destination.store !== destination.store ||
        entry.destination.resources !== destination.resources
      )
        return current
      const next = new Map(current)
      next.delete(destination.conversationId)
      return next
    })
  const activeRefusal = refused.get(chat.active.id)
  const refusal =
    activeRefusal?.destination.store === store &&
    activeRefusal.destination.resources === resources
      ? activeRefusal.refusal
      : null
  function attach(
    held: readonly File[],
    linked: readonly ChosenFile[],
    destination: AttachmentDestination,
  ) {
    if (!mounted.current) return
    if (!held.length && !linked.length) return
    const target = conversationsOf(destination).find(
      (conversation) => conversation.id === destination.conversationId,
    )
    if (!target) {
      refuseClosedConversation(destination)
      return
    }
    if (
      target.remote?.capabilities.imageInput === false &&
      held.some((file) => isImageFile(declaredMediaType(file.name, file.type)))
    ) {
      refuse({ reason: "images-not-supported" }, destination)
      return
    }
    const targetFiles = target.draft.filter((part) => part.type === "file")
    const tooLarge = held.filter((file) => file.size > MAX_ATTACHMENT_BYTES)
    if (tooLarge.length > 0) {
      refuse(
        {
          reason: "file-too-large",
          files: tooLarge.map((file) => ({ name: file.name, type: file.type })),
        },
        destination,
      )
      return
    }
    if (targetFiles.length + held.length + linked.length > MAX_DRAFT_ATTACHMENTS) {
      refuse({ reason: "too-many-files" }, destination)
      return
    }
    const carrying = targetFiles
      .filter((file) => !linkedFile(file.resource))
      .map((file) => file.resource)
    if (
      [...carrying, ...held].reduce((total, file) => total + file.size, 0) >
      MAX_DRAFT_ATTACHMENT_BYTES
    ) {
      refuse({ reason: "draft-too-large" }, destination)
      return
    }
    if (
      !destination.resources.canAdd(held.reduce((total, file) => total + file.size, 0))
    ) {
      refuse(
        {
          reason: "window-budget",
          maxMiB: MAX_SESSION_ATTACHMENT_BYTES / MIB,
          draftsHoldFiles: conversationsOf(destination).some((conversation) =>
            conversation.draft.some((part) => part.type === "file"),
          ),
        },
        destination,
      )
      return
    }
    answerRefusal(destination)
    try {
      destination.attachFiles(
        [...destination.resources.add(held), ...destination.resources.addChosen(linked)],
        destination.conversationId,
      )
    } catch {
      refuse({ reason: "unreadable-files" }, destination)
    }
  }

  function addFiles(
    selected: readonly File[],
    target: AttachmentDestination | string = currentDestination(),
  ) {
    const destination = typeof target === "string" ? currentDestination(target) : target
    attach(selected, [], destination)
  }

  async function chooseFiles(destination = currentDestination()) {
    if (!mounted.current) return
    if (browserPicker.current) {
      refuse({ reason: "picker-unavailable" }, destination)
      return
    }
    const requestId: PickerRequestId = `p-${crypto.randomUUID()}`
    if (
      [...operationsRef.current].some(
        (operation) => operation.pickerRequestId === requestId,
      )
    ) {
      refuse({ reason: "picker-unavailable" }, destination)
      return
    }
    const pickerOperation: AttachmentOperation = {
      destination,
      files: [],
      pickerRequestId: requestId,
    }
    operationsRef.current.add(pickerOperation)
    if (mounted.current) setOperations(new Set(operationsRef.current))
    let chosen
    let retainForBrowser = false
    try {
      chosen = await chooseAttachmentFiles(requestId)
      if (!operationIsActive(pickerOperation)) return
      if (chosen === null) {
        const input = inputRef.current
        if (!input || browserPicker.current) {
          refuse({ reason: "picker-unavailable" }, destination)
          return
        }
        browserPicker.current = pickerOperation
        try {
          input.click()
          retainForBrowser = true
        } catch (error) {
          if (browserPicker.current === pickerOperation) browserPicker.current = null
          refuse(pickerRefusal(error), destination)
        }
        return
      }
    } catch (error) {
      if (operationIsActive(pickerOperation)) refuse(pickerRefusal(error), destination)
      return
    } finally {
      if (!retainForBrowser) finishPickerOperation(pickerOperation)
    }
    await addChosenFiles(chosen, destination)
  }

  function completeBrowserPicker(files: readonly File[]) {
    const operation = browserPicker.current
    browserPicker.current = null
    if (!operation || !operationIsActive(operation)) return
    finishPickerOperation(operation)
    if (files.length > 0) addFiles(files, operation.destination)
  }

  const stillOpen = (destination: AttachmentDestination) =>
    conversationsOf(destination).some(
      (conversation) => conversation.id === destination.conversationId,
    )

  function beginPending(
    destination: AttachmentDestination,
    files: { name: string; mimeType: string; previewUrl?: string }[],
    controller?: AbortController,
  ) {
    if (!mounted.current) return null
    if (
      [...operationsRef.current].some(
        (operation) =>
          !operation.pickerRequestId &&
          operation.destination.store === destination.store &&
          operation.destination.resources === destination.resources,
      )
    ) {
      refuse({ reason: "reading-files" }, destination)
      return null
    }
    const operation: AttachmentOperation = {
      destination,
      files,
      ...(controller ? { controller } : {}),
    }
    operationsRef.current.add(operation)
    if (mounted.current) setOperations(new Set(operationsRef.current))
    answerRefusal(destination)
    return operation
  }

  function finishOperation(operation: AttachmentOperation) {
    if (!operationsRef.current.delete(operation)) return
    if (mounted.current) setOperations(new Set(operationsRef.current))
  }

  const finishPickerOperation = React.useCallback((operation: AttachmentOperation) => {
    if (operationsRef.current.delete(operation) && mounted.current)
      setOperations(new Set(operationsRef.current))
    const requestId = operation.pickerRequestId
    if (!requestId || !mounted.current) return
    setReadying((current) => {
      const next = new Map(current)
      for (const id of next.keys()) {
        if (id.startsWith(`${requestId}:`)) next.delete(id)
      }
      return next
    })
  }, [])

  const cancelBrowserPicker = React.useCallback(() => {
    const operation = browserPicker.current
    browserPicker.current = null
    if (operation) finishPickerOperation(operation)
  }, [finishPickerOperation])

  React.useEffect(() => {
    const input = inputRef.current
    if (!input) return
    input.addEventListener("cancel", cancelBrowserPicker)
    return () => input.removeEventListener("cancel", cancelBrowserPicker)
  }, [cancelBrowserPicker])

  const operationIsActive = (operation: AttachmentOperation) =>
    mounted.current && operationsRef.current.has(operation)

  async function addChosenFiles(
    chosen: readonly ChosenFile[],
    target: AttachmentDestination | string = currentDestination(),
  ) {
    if (!mounted.current) return
    const destination = typeof target === "string" ? currentDestination(target) : target
    if (!chosen.length) return
    if (!stillOpen(destination)) {
      refuseClosedConversation(destination)
      return
    }
    const image = (file: ChosenFile) =>
      isImageFile(declaredMediaType(file.name, file.mimeType))
    const images = chosen.filter(image)
    const linked = chosen.filter((file) => !image(file))
    const unusable = linked.find((file) => !linkablePath(file.path))
    if (unusable) {
      refuse({ reason: "file-not-linkable", name: unusable.name }, destination)
      return
    }
    if (!images.length) {
      attach([], linked, destination)
      return
    }
    const operation = beginPending(
      destination,
      images.map((image) => ({ name: image.name, mimeType: image.mimeType })),
    )
    if (!operation) return
    let held: File[]
    try {
      held = await Promise.all(
        images.map(async (image) => {
          const bytes = await readAttachmentBytes(image.ticket)
          if (bytes === null) throw new Error("no native host to read a file with")
          return new File([bytes], image.name, {
            type: declaredMediaType(image.name, image.mimeType),
          })
        }),
      )
      if (!operationIsActive(operation)) return
    } catch (error) {
      if (operationIsActive(operation)) refuse(pickerRefusal(error), destination)
      return
    } finally {
      finishOperation(operation)
    }
    attach(held, linked, destination)
  }

  async function addImageUrl(
    url: string,
    target: AttachmentDestination | string = currentDestination(),
  ) {
    const destination = typeof target === "string" ? currentDestination(target) : target
    const controller = new AbortController()
    const operation = beginPending(
      destination,
      [{ name: "Image", mimeType: "image/" }],
      controller,
    )
    if (!operation) return
    try {
      const file = await readDroppedImage(url, controller.signal, MAX_ATTACHMENT_BYTES)
      if (!operationIsActive(operation)) return
      finishOperation(operation)
      attach([file], [], destination)
    } catch {
      if (operationIsActive(operation))
        refuse({ reason: "unreadable-image-url" }, destination)
    } finally {
      finishOperation(operation)
    }
  }
  return {
    inputRef,
    completeBrowserPicker,
    cancelBrowserPicker,
    isPending: (conversationId: string) =>
      [...operations].some(
        (operation) =>
          !operation.pickerRequestId &&
          operation.destination.store === store &&
          operation.destination.resources === resources &&
          operation.destination.conversationId === conversationId,
      ) ||
      [...readying.values()].some(
        (file) =>
          file.destination.store === store &&
          file.destination.resources === resources &&
          file.destination.conversationId === conversationId,
      ),
    pendingFiles: [
      ...[...operations]
        .filter(
          (operation) =>
            !operation.pickerRequestId &&
            operation.destination.store === store &&
            operation.destination.resources === resources &&
            operation.destination.conversationId === chat.active.id,
        )
        .flatMap((operation) => operation.files),
      ...[...readying.values()]
        .filter(
          (file) =>
            file.destination.store === store &&
            file.destination.resources === resources &&
            file.destination.conversationId === chat.active.id,
        )
        .map((file) => ({ name: file.name, mimeType: "", previewUrl: undefined })),
    ],
    files,
    reading: [...operations].some(
      (operation) =>
        !operation.pickerRequestId &&
        operation.destination.store === store &&
        operation.destination.resources === resources &&
        operation.destination.conversationId === chat.active.id,
    ),
    refusal,
    refuse: (
      refusal: AttachmentRefusal,
      target: AttachmentDestination | string = currentDestination(),
    ) => refuse(refusal, target),
    draftSent: (id: string) => answerRefusal(currentDestination(id)),
    clearRefusal: () => answerRefusal(currentDestination()),
    addFiles,
    addImageUrl,
    consumeDropDestination,
    captureDestination: currentDestination,
    isCurrent: (destination: AttachmentDestination) =>
      destinationIsCurrent(destination) &&
      destination.conversationId === activeId.current,
    chooseFiles: () => void chooseFiles(currentDestination()),
    addChosenFiles,
    viewed:
      viewed?.destination.store === store &&
      viewed.destination.resources === resources &&
      viewed.destination.conversationId === chat.active.id
        ? (chat.active.draft.find(
            (part): part is FileAttachment =>
              part.type === "file" && part.placementId === viewed.placementId,
          ) ?? null)
        : null,
    open: (file: FileAttachment) =>
      setViewed({
        destination: currentDestination(),
        placementId: file.placementId,
      }),
    close: () => setViewed(null),
    remove: (id: string) => {
      chat.removeFile(id)
      answerRefusal(currentDestination())
      if (viewed?.placementId === id) setViewed(null)
    },
  }
}
