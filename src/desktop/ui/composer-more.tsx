import { useRef, useState } from "react"
import { useClearsComposer } from "./clears-composer"
import {
  said,
  type ComposerAccess,
  type ComposerImages,
  type ComposerNote,
  type ComposerVoice,
} from "./composer"
import { AccessModeRows } from "./composer-access-picker"
import { DesktopIcon } from "./icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuLabel,
  MenuSeparator,
} from "./menu"
import { tooltip } from "./tooltip"

function useFilePicker(onFiles: ((files: File[]) => void) | undefined) {
  const input = useRef<HTMLInputElement>(null)
  const element = onFiles ? (
    <input
      ref={input}
      type="file"
      multiple
      hidden
      aria-hidden="true"
      tabIndex={-1}
      className="desktop-composer-attach-input"
      onChange={(event) => {
        const files = Array.from(event.currentTarget.files ?? [])
        event.currentTarget.value = ""
        if (files.length) onFiles(files)
      }}
    />
  ) : null
  return { element, pick: () => input.current?.click() }
}

function together(
  notes: readonly (ComposerNote | undefined)[],
): ComposerNote | undefined {
  const given = notes.filter((each) => each !== undefined)
  if (given.length === 0) return undefined
  return {
    tone: given.some((each) => each.tone === "warning") ? "warning" : "neutral",
    text: given.map((each) => each.text).join("\n"),
  }
}

export function ComposerMore({
  attach,
  voice,
  access,
  givesAccess,
}: {
  attach: ComposerImages | undefined
  voice: ComposerVoice | undefined
  access: ComposerAccess | undefined
  givesAccess: boolean
}) {
  const files = useFilePicker(attach?.onPaste)
  const [open, setOpen] = useState(false)
  const { trigger, side, sideOffset } = useClearsComposer(open, "top")
  if (!attach && !voice && !givesAccess) return null
  const note = together([attach?.note, givesAccess ? access?.note : undefined])
  const full = givesAccess && access?.value === "full-access"
  const holds = [
    ...(attach ? ["files"] : []),
    ...(givesAccess ? ["access"] : []),
    ...(voice ? ["voice call"] : []),
  ].join(", ")
  return (
    <>
      {files.element}
      <DropdownMenu open={open} onOpenChange={setOpen}>
        <DropdownMenuTrigger asChild>
          <button
            ref={trigger}
            type="button"
            className="desktop-chip desktop-composer-more"
            data-access-mode={givesAccess ? (access?.value ?? "ask-approval") : undefined}
            aria-label={full ? "More, full access is on" : "More"}
            {...said(note)}
            {...tooltip(
              note?.text ??
                (full
                  ? "Full access is on"
                  : `${holds.charAt(0).toUpperCase()}${holds.slice(1)}`),
              { side: "above" },
            )}
          >
            <DesktopIcon name="add" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          side={side}
          align="start"
          sideOffset={sideOffset}
          className="desktop-composer-more-menu"
        >
          {attach ? (
            <MenuItem onSelect={files.pick} {...said(attach.note)}>
              <DesktopIcon name="file" />
              Attach files
            </MenuItem>
          ) : null}
          {voice ? (
            <MenuItem disabled={voice.active} onSelect={voice.start}>
              <DesktopIcon name="voice" />
              {voice.active ? "In a voice call" : "Start a voice call"}
            </MenuItem>
          ) : null}
          {givesAccess ? (
            <>
              {attach || voice ? <MenuSeparator /> : null}
              <MenuLabel>Access</MenuLabel>
              <AccessModeRows access={access} />
            </>
          ) : null}
        </DropdownMenuContent>
      </DropdownMenu>
    </>
  )
}
