import { Fragment } from "react"
import "./highlight.css"

export function Highlight({ text, hits }: { text: string; hits: readonly number[] }) {
  if (hits.length === 0) return <>{text}</>
  const matched = new Set(hits)
  return (
    <>
      {[...text].map((char, index) =>
        matched.has(index) ? (
          <mark key={index} className="fuzzy-hit">
            {char}
          </mark>
        ) : (
          <Fragment key={index}>{char}</Fragment>
        ),
      )}
    </>
  )
}
