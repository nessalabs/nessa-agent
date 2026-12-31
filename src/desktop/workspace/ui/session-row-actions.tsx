import { useEffect, useRef, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import {
  deleteAsked,
  deleteClosed,
  deleteSession,
  renameDrafted,
  renameEnded,
  renameSession,
  renameStarted,
} from "../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../adapters/store/hooks"
import { selectDeleteAsked, selectRenameDraft } from "../adapters/store/selectors"
import { focusRowPlace, rowPlace, type RowPlace } from "./row-focus"
import "./session-row-actions.css"
import { composing } from "../../../dom/composing"

export interface SessionRowActions {
  readonly ref: (node: HTMLElement | null) => void
  readonly items: { readonly onRename: () => void; readonly onDelete: () => void }
  readonly onMenuOpen: (open: boolean) => void
  readonly onCloseAutoFocus: (event: Event) => void
  readonly renaming: boolean
  readonly title: (title: string) => ReactNode
}

interface Opened {
  readonly place: RowPlace | null
  readonly from: Element | null
}

let deleteFrom: Opened | null = null

function giveBack(opened: Opened | null) {
  const from = opened?.from
  if (from instanceof HTMLElement && from.isConnected && from !== from.ownerDocument.body)
    from.focus({ preventScroll: true })
  else focusRowPlace(opened?.place ?? null)
}

export function useSessionRowActions(sessionId: string): SessionRowActions {
  const dispatch = useWorkspaceDispatch()
  const draft = useWorkspaceSelector((state) => selectRenameDraft(state, sessionId))
  const handOff = useRef(false)
  const node = useRef<HTMLElement | null>(null)
  const opened = useRef<Opened | null>(null)
  return {
    ref: (next) => {
      node.current = next
    },
    items: {
      onRename: () => {
        handOff.current = true
        dispatch(renameStarted({ sessionId }))
      },
      onDelete: () => {
        handOff.current = true
        deleteFrom = opened.current ?? { place: rowPlace(node.current), from: null }
        dispatch(deleteAsked({ sessionId }))
      },
    },
    onMenuOpen: (open) => {
      if (open)
        opened.current = {
          place: rowPlace(node.current),
          from: node.current?.ownerDocument.activeElement ?? null,
        }
    },
    onCloseAutoFocus: (event) => {
      const asked = opened.current
      opened.current = null
      event.preventDefault()
      if (handOff.current) {
        handOff.current = false
        return
      }
      giveBack(asked ?? { place: rowPlace(node.current), from: null })
    },
    renaming: draft !== null,
    title: (title) =>
      draft === null ? (
        title
      ) : (
        <RenameField
          title={title}
          draft={draft}
          onDraft={(next) => dispatch(renameDrafted({ sessionId, draft: next }))}
          onDone={(next) => {
            dispatch(renameEnded({ sessionId }))
            if (next !== null)
              void dispatch(
                renameSession({ sessionId, title: next, initiator: "person" }),
              )
          }}
        />
      ),
  }
}

export function RenameField({
  title,
  draft,
  onDraft,
  onDone,
  label = "Chat title",
}: {
  title: string
  label?: string
  draft: string
  onDraft: (draft: string) => void
  onDone: (next: string | null) => void
}) {
  const input = useRef<HTMLInputElement>(null)
  const untouched = useRef(draft === title)
  useEffect(() => {
    input.current?.focus()
    if (untouched.current) input.current?.select()
  }, [])
  const done = useRef(false)
  const finish = (next: string | null) => {
    if (done.current) return
    done.current = true
    onDone(next)
  }
  return (
    <Input
      ref={input}
      className="workspace-rename"
      aria-label={label}
      data-session-rename=""
      value={draft}
      spellCheck={false}
      onChange={(event) => onDraft(event.target.value)}
      onBlur={() => finish(draft)}
      onClick={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        event.stopPropagation()
        if (event.key !== "Enter" && event.key !== "Escape") return
        if (composing(event)) return
        event.preventDefault()
        finish(event.key === "Enter" ? draft : null)
        event.currentTarget.parentElement
          ?.closest<HTMLElement>("[tabindex]")
          ?.focus({ preventScroll: true })
      }}
    />
  )
}

export function DeleteSessionHost() {
  const dispatch = useWorkspaceDispatch()
  const sessionId = useWorkspaceSelector(selectDeleteAsked)
  const cancel = useRef<HTMLButtonElement>(null)
  if (sessionId === null) return null
  const close = () => dispatch(deleteClosed())
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) close()
      }}
      onCloseAutoFocus={(event) => {
        event.preventDefault()
        const asked = deleteFrom
        deleteFrom = null
        giveBack(asked)
      }}
      size="sm"
      title="Delete this chat?"
      description="It can’t be brought back."
      showCloseButton={false}
      data-delete-session=""
      initialFocus={cancel}
      footer={
        <>
          <DialogClose asChild>
            <Button ref={cancel} variant="tinted">
              Cancel
            </Button>
          </DialogClose>
          <Button
            variant="destructive"
            data-delete-action="confirm"
            onClick={() => {
              close()
              void dispatch(deleteSession({ sessionId, initiator: "person" }))
            }}
          >
            Delete
          </Button>
        </>
      }
    />
  )
}
