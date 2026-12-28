import { useEffect, useRef } from "react"
import type { NewFolder } from "./use-folder-view"

export function NewFolderName({
  fresh: { name, making, refused },
  onName,
  onDone,
  onDrop,
}: {
  fresh: NewFolder
  onName: (name: string) => void
  onDone: (enter: boolean) => void
  onDrop: () => void
}) {
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => {
    if (refused !== null) field.current?.focus()
  }, [refused])
  return (
    <input
      ref={field}
      autoFocus
      className="folder-naming"
      aria-label="Name of the new folder"
      autoComplete="off"
      spellCheck={false}
      readOnly={making}
      value={name}
      onFocus={(event) => event.target.select()}
      onChange={(event) => onName(event.target.value)}
      onPointerDown={(event) => event.stopPropagation()}
      onClick={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      onBlur={() => {
        if (document.hasFocus()) onDone(false)
      }}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return
        if (event.key !== "Enter" && event.key !== "Escape") return
        event.preventDefault()
        event.stopPropagation()
        if (event.key === "Enter") onDone(true)
        else onDrop()
      }}
    />
  )
}
