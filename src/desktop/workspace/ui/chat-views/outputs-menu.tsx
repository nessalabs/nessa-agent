import { useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { useReadHeldFile } from "../../../../conversation"
import { openOutputWindow, toBase64 } from "../../../../host"
import {
  AppNotPlacedError,
  refusalWords,
} from "../../../installed-apps/adapters/installed-apps-gateway"
import { useInstallPage } from "../../../installed-apps/ui/use-install-page"
import { DesktopIcon, type DesktopIconRole } from "../../../ui/icons"
import { MenuItem, MenuSeparator } from "../../../ui/menu"
import { useRaiseFailure, useResolveFailure } from "../../../toasts"
import "./outputs-menu.css"
import {
  deleteOutput,
  pinOutput,
  refreshOutputs,
  unpinOutput,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutputPins, selectOutputsDeletable } from "../../adapters/store/selectors"
import { appIdFor, outputActions, type OutputAction } from "../../model/output-actions"
import { isPinned } from "../../model/output-pins"
import { artifactHolder, artifactIdentity, type ArtifactKey } from "../../model/artifacts"
import type { FilePart } from "../../model/transcript"

type Asked = { readonly kind: "delete"; readonly file: FilePart }

export function useOutputsMenu({
  gatewayId,
  sessionId,
  file,
  refresh = true,
  onDeleted,
}: {
  gatewayId: string
  sessionId: string | undefined
  file: FilePart | undefined
  refresh?: boolean
  onDeleted?: () => void
}): { menu: ReactNode; dialogs: ReactNode } {
  const dispatch = useWorkspaceDispatch()
  const pins = useWorkspaceSelector(selectOutputPins)
  const deletable = useWorkspaceSelector(selectOutputsDeletable)
  const keyed = (target: FilePart): ArtifactKey => ({
    gatewayId,
    artifactId: target.artifactId,
    ...(sessionId === undefined ? {} : { sessionId }),
  })
  const read = useReadHeldFile(file && artifactHolder(keyed(file)))
  const install = useInstallPage()
  const [asked, setAsked] = useState<Asked | null>(null)
  const [deleting, setDeleting] = useState(false)
  const pinned = file && sessionId ? isPinned(pins, sessionId, file) : false
  const groups = outputActions(file, {
    openWindow: read !== undefined,
    installApp: read !== undefined && install !== undefined,
    pin: sessionId !== undefined,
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
    `output:${action}:${artifactIdentity(keyed(target))}`

  const choose = (action: OutputAction) => {
    if (action === "refresh") {
      if (sessionId !== undefined) dispatch(refreshOutputs({ sessionId }))
      return
    }
    if (!file) return
    switch (action) {
      case "openWindow":
        void bytesOf(file)
          .then((bytes) =>
            openOutputWindow({ name: file.name, mimeType: file.mediaType, bytes }),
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
        if (sessionId === undefined) return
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
              <MenuItem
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
              </MenuItem>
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
        title={`Delete ${asked.file.title ?? asked.file.name}?`}
        description={`It’s removed from the Library and every chat, with its versions, for good.${sessionId === undefined ? "" : " Someone else’s only leaves this chat."}`}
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
                void dispatch(deleteOutput(keyed(target))).then(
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
                      title: `Couldn’t delete ${target.title ?? target.name}`,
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
      {separated ? <MenuSeparator /> : null}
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
