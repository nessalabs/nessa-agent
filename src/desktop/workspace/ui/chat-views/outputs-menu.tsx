import { useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { DropdownMenuItem, DropdownMenuSeparator } from "@nessa-ui/react/dropdown-menu"
import { useReadHeldFile } from "../../../../conversation"
import { openOutputWindow, toBase64 } from "../../../../host"
import {
  AppNotPlacedError,
  refusalWords,
} from "../../../installed-apps/adapters/installed-apps-gateway"
import { useInstallPage } from "../../../installed-apps/ui/installed-apps-tab"
import { DesktopIcon, type DesktopIconRole } from "../../../ui/icons"
import { useRaiseFailure, useResolveFailure } from "../../../toasts"
import "./outputs-menu.css"
import {
  pinOutput,
  refreshOutputs,
  unpinOutput,
  unpublishOutput,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutputPins, selectOutputsDeletable } from "../../adapters/store/selectors"
import { appIdFor, outputActions, type OutputAction } from "../../model/output-actions"
import { isPinned } from "../../model/output-pins"
import type { FilePart } from "../../model/transcript"

type Asked = { readonly kind: "delete"; readonly file: FilePart }

export function useOutputsMenu({
  sessionId,
  file,
  refresh = true,
  onDeleted,
}: {
  sessionId: string
  file: FilePart | undefined
  refresh?: boolean
  onDeleted?: () => void
}): { menu: ReactNode; dialogs: ReactNode } {
  const dispatch = useWorkspaceDispatch()
  const pins = useWorkspaceSelector(selectOutputPins)
  const deletable = useWorkspaceSelector(selectOutputsDeletable)
  const read = useReadHeldFile(sessionId)
  const install = useInstallPage()
  const [asked, setAsked] = useState<Asked | null>(null)
  const [deleting, setDeleting] = useState(false)
  const pinned = file ? isPinned(pins, sessionId, file) : false
  const groups = outputActions(file, {
    openWindow: read !== undefined,
    installApp: read !== undefined && install !== undefined,
    pin: true,
    delete: deletable,
    refresh,
  })

  const bytesOf = async (target: FilePart) => {
    if (!read) throw new Error("This file is not held here")
    return new Uint8Array(
      await (await read(target, new AbortController().signal)).arrayBuffer(),
    )
  }
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const keyOf = (action: OutputAction, target: FilePart) =>
    `output:${action}:${sessionId}:${target.artifactId}`

  const choose = (action: OutputAction) => {
    if (action === "refresh") {
      dispatch(refreshOutputs({ sessionId }))
      return
    }
    if (!file) return
    switch (action) {
      case "openWindow":
        void bytesOf(file)
          .then((bytes) =>
            openOutputWindow({ name: file.name, mimeType: file.mimeType, bytes }),
          )
          .then(
            () => resolve(keyOf(action, file)),
            () =>
              raise({
                key: keyOf(action, file),
                title: "Couldn’t open a window",
                body: "Try again in a moment.",
              }),
          )
        return
      case "pin":
        dispatch(
          pinned ? unpinOutput({ sessionId, file }) : pinOutput({ sessionId, file }),
        )
        return
      case "installApp":
        if (!install) return
        void bytesOf(file)
          .then((bytes) => install(appIdFor(file.name), toBase64(bytes)))
          .then(
            () => resolve(keyOf(action, file)),
            (cause: unknown) =>
              raise({
                key: keyOf(action, file),
                title:
                  cause instanceof AppNotPlacedError
                    ? "Couldn’t finish setting up this page"
                    : "Couldn’t install this page",
                body: refusalWords(cause),
              }),
          )
        return
      case "delete":
        setAsked({ kind: "delete", file })
        return
    }
  }

  const menu =
    groups.length === 0 ? undefined : (
      <>
        {groups.map((group, index) => (
          <Group key={group.join()} separated={index > 0}>
            {group.map((action) => (
              <DropdownMenuItem
                key={action}
                data-output-action={action}
                variant={action === "delete" ? "destructive" : "default"}
                onSelect={() => choose(action)}
              >
                <DesktopIcon name={iconOf(action, pinned)} size={16} aria-hidden="true" />
                <span className="outputs-menu-label">{labelOf(action, pinned)}</span>
                {action === "installApp" ? (
                  <span className="outputs-menu-tag">Beta</span>
                ) : null}
              </DropdownMenuItem>
            ))}
          </Group>
        ))}
      </>
    )

  const cancel = useRef<HTMLButtonElement>(null)
  const close = () => {
    if (!deleting) setAsked(null)
  }
  const dialogs =
    asked === null ? null : (
      <Dialog
        open
        onOpenChange={(next) => {
          if (!next) close()
        }}
        size="sm"
        title={`Delete ${asked.file.name}?`}
        description="It’s removed from Outputs with its versions, for good."
        showCloseButton={false}
        data-delete-output=""
        initialFocus={cancel}
        footer={
          <>
            <DialogClose asChild>
              <Button ref={cancel} variant="outline" disabled={deleting}>
                Cancel
              </Button>
            </DialogClose>
            <Button
              variant="destructive"
              data-delete-output-action="confirm"
              disabled={deleting}
              onClick={() => {
                const target = asked.file
                const key = keyOf("delete", target)
                setDeleting(true)
                void dispatch(unpublishOutput({ sessionId, file: target })).then(
                  () => {
                    setDeleting(false)
                    setAsked(null)
                    resolve(key)
                    onDeleted?.()
                  },
                  () => {
                    setDeleting(false)
                    setAsked(null)
                    raise({
                      key,
                      title: `Couldn’t delete ${target.name}`,
                      body: "Try again.",
                    })
                  },
                )
              }}
            >
              Delete
            </Button>
          </>
        }
      />
    )

  return { menu, dialogs }
}

function Group({ separated, children }: { separated: boolean; children: ReactNode }) {
  return (
    <>
      {separated ? <DropdownMenuSeparator /> : null}
      {children}
    </>
  )
}

function iconOf(action: OutputAction, pinned: boolean): DesktopIconRole {
  switch (action) {
    case "openWindow":
      return "openWindow"
    case "pin":
      return pinned ? "unpin" : "pin"
    case "installApp":
      return "installApp"
    case "refresh":
      return "refresh"
    case "delete":
      return "delete"
  }
}

function labelOf(action: OutputAction, pinned: boolean): string {
  switch (action) {
    case "openWindow":
      return "Open in new window"
    case "pin":
      return pinned ? "Unpin from sidebar" : "Pin to sidebar"
    case "installApp":
      return "Install as app"
    case "refresh":
      return "Refresh"
    case "delete":
      return "Delete"
  }
}
