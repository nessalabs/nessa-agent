import { useEffect, useMemo, useRef } from "react"
import { Button } from "@nessa-ui/react/button"
import { headingsOf, type Heading } from "../model/words"
import type { Draft } from "./definitions-context"
import { Contents } from "./contents"
import { bringTo } from "./scrolling"

export function Editor({
  draft,
  onDraft,
  onCancel,
  onSave,
  busy,
}: {
  draft: Draft
  onDraft: (draft: Draft) => void
  onCancel: () => void
  onSave: (() => void) | undefined
  busy: boolean
}) {
  const first = useRef<HTMLTextAreaElement>(null)
  const area = useRef<HTMLTextAreaElement>(null)
  const mirror = useRef<HTMLDivElement>(null)
  const headings = useMemo(() => headingsOf(draft.body), [draft.body])
  useEffect(() => {
    const start = first.current?.value ? area.current : first.current
    start?.focus({ preventScroll: true })
    start?.setSelectionRange(0, 0)
  }, [])
  const goTo = ({ from }: Heading) => {
    const text = mirror.current?.firstChild
    if (!text) return
    const range = new Range()
    range.setStart(text, from)
    range.setEnd(text, from + 1)
    bringTo(range, 64)
    area.current?.focus({ preventScroll: true })
    area.current?.setSelectionRange(from, from)
  }
  return (
    <div className="defs-editor">
      <div className="defs-bar">
        <Contents headings={headings} onChoose={goTo} />
        <span className="defs-gap" />
        <Button variant="ghost" size="28" disabled={busy} onClick={onCancel}>
          Cancel
        </Button>
        <Button size="28" disabled={busy || !onSave} onClick={onSave}>
          Save
        </Button>
      </div>
      <label className="defs-field">
        When to use it
        <textarea
          ref={first}
          rows={2}
          readOnly={busy}
          value={draft.description}
          onChange={(event) =>
            onDraft({ ...draft, description: event.target.value.replace(/\n/g, " ") })
          }
        />
      </label>
      <label className="defs-field">
        Text
        <span className="defs-grows">
          <span ref={mirror} className="defs-mirror" aria-hidden="true">
            {`${draft.body}\n`}
          </span>
          <textarea
            ref={area}
            value={draft.body}
            spellCheck={false}
            readOnly={busy}
            onChange={(event) => onDraft({ ...draft, body: event.target.value })}
          />
        </span>
      </label>
    </div>
  )
}
