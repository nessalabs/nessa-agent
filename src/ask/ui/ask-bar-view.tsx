import { useLayoutEffect, useRef, useState, useSyncExternalStore } from "react"
import { PillComposer, PillComposerRow } from "@nessa-ui/react/pill-composer"

import type { HeardWords } from "../../dictation/model/dictation"
import { Wave } from "../../dictation/ui/wave"
import { useColorScheme } from "../../panel/adapters/color-scheme"
import type { AskBar, AskBarShown } from "../application/ask-bar"
import "./ask-bar.css"

type Drawn = Exclude<AskBarShown, { readonly kind: "gone" }>

export function AskBarView({
  bar,
}: {
  bar: Pick<AskBar, "snapshot" | "subscribe" | "level">
}) {
  useColorScheme()
  const shown = useSyncExternalStore(bar.subscribe, bar.snapshot)
  const [last, setLast] = useState<Drawn | null>(null)
  if (shown.kind !== "gone" && shown !== last) setLast(shown)
  const drawn = shown.kind === "gone" ? last : shown
  if (!drawn) return null
  return (
    <div className="ask-bar" data-shown={shown.kind !== "gone"}>
      <PillComposer
        generating={drawn.kind === "hearing"}
        onSubmit={(event) => event.preventDefault()}
      >
        <PillComposerRow>
          <Inside shown={drawn} level={bar.level} />
        </PillComposerRow>
      </PillComposer>
    </div>
  )
}

function Inside({ shown, level }: { shown: Drawn; level: () => number }) {
  switch (shown.kind) {
    case "hearing":
      return (
        <>
          <div className="ask-bar-text nessa-text-4">
            <Heard heard={shown.heard} />
            {shown.seen ? null : (
              <p className="ask-bar-quiet nessa-text-3">
                No picture: allow Screen Recording
              </p>
            )}
          </div>
          <Wave level={level} className="ask-bar-wave" />
        </>
      )
    case "getting":
      return (
        <div className="ask-bar-text ask-bar-alone nessa-text-4" role="status">
          <p>Getting speech ready, only this once</p>
          <progress
            className="ask-bar-progress"
            aria-label="Getting speech ready"
            value={shown.progress}
          />
        </div>
      )
    case "notice":
      return (
        <div className="ask-bar-text ask-bar-alone nessa-text-4" role="status">
          <p>{shown.notice.title}</p>
          {shown.notice.body ? (
            <p className="ask-bar-quiet nessa-text-3">{shown.notice.body}</p>
          ) : null}
        </div>
      )
  }
}

function Heard({ heard }: { heard: HeardWords }) {
  const words = useRef<HTMLParagraphElement>(null)
  const settled = heard.settled.trim()
  const open = heard.open.trim()
  useLayoutEffect(() => {
    const box = words.current
    if (box) box.scrollTop = box.scrollHeight
  }, [settled, open])
  return (
    <p ref={words} className="ask-bar-words" role="status">
      {settled}
      {settled && open ? " " : ""}
      <span className="ask-bar-open">{open || (settled ? "" : "Listening…")}</span>
    </p>
  )
}
