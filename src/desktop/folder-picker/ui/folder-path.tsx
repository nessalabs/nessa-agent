import { useEffect, useRef } from "react"
import { DesktopIcon } from "../../ui/icons"
import { goTo, type FolderAbove } from "../model/folder-view"
import { typedRefusalNotes } from "../model/folder-view"
import type { PickerMachine } from "../model/picker-machines"
import { FolderGlyph } from "./folder-glyph"
import type { FolderViewHeld } from "./use-folder-view"

const shownNarrow = 4

export function FolderPath({
  view,
  machine,
  steps,
  onLeft,
}: {
  view: FolderViewHeld
  machine: PickerMachine | undefined
  steps: readonly (FolderAbove | null)[]
  onLeft: () => void
}) {
  const here = steps.at(-1)?.path ?? ""
  const folds = steps.length > shownNarrow
  if (view.typed !== null) return <PathField view={view} onLeft={onLeft} />
  return (
    <ol
      className="folder-path"
      aria-label="Path"
      title="Type a path"
      onClick={(event) => {
        if (event.target === event.currentTarget) view.startPath(here)
      }}
    >
      {steps.map((step, at) => {
        const last = at === steps.length - 1
        return (
          <li
            key={step?.path ?? "between"}
            data-folds={(folds && at > 0 && at < steps.length - 2) || undefined}
          >
            {at > 0 ? <DesktopIcon name="chevronRight" size={10} /> : null}
            {folds && at === steps.length - 2 ? (
              <span className="folder-folded" aria-label="More folders">
                …
                <DesktopIcon name="chevronRight" size={10} />
              </span>
            ) : null}
            {step === null ? (
              <span aria-label="More folders">…</span>
            ) : (
              <button
                type="button"
                title={last ? "Type a path" : step.path}
                data-folder-here={last || undefined}
                onClick={() => {
                  if (last) return view.startPath(here)
                  view.search("")
                  view.move((all) => goTo(all, step.path))
                }}
              >
                {at === 0 ? (
                  <DesktopIcon
                    name={machine?.cloud ? "cloudDevice" : "device"}
                    size={16}
                  />
                ) : (
                  <FolderGlyph />
                )}
                <span>{at === 0 ? (machine?.name ?? "Not connected") : step.name}</span>
              </button>
            )}
          </li>
        )
      })}
    </ol>
  )
}

function PathField({ view, onLeft }: { view: FolderViewHeld; onLeft: () => void }) {
  const field = useRef<HTMLInputElement>(null)
  const refused = view.typed?.refused ?? null
  useEffect(() => {
    if (refused !== null) field.current?.focus()
  }, [refused])
  return (
    <input
      ref={field}
      autoFocus
      className="folder-typed"
      aria-label="Path of the folder"
      placeholder="Type or paste a path"
      autoComplete="off"
      autoCapitalize="off"
      spellCheck={false}
      aria-invalid={refused !== null || undefined}
      title={refused === null ? undefined : typedRefusalNotes[refused]}
      readOnly={view.typed?.going}
      value={view.typed?.text ?? ""}
      onFocus={(event) => {
        const { value } = event.target
        event.target.setSelectionRange(value.length > 1 ? 0 : 1, value.length)
      }}
      onChange={(event) => view.typePath(event.target.value)}
      onBlur={({ relatedTarget, currentTarget }) => {
        const row = currentTarget.closest(".folder-foot")
        if (document.hasFocus() && !row?.contains(relatedTarget)) view.dropPath()
      }}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return
        if (event.key !== "Enter" && event.key !== "Escape") return
        event.preventDefault()
        event.stopPropagation()
        if (event.key === "Escape") {
          view.dropPath()
          onLeft()
        } else
          void view.goTyped().then((path) => {
            if (path !== null) onLeft()
          })
      }}
    />
  )
}
