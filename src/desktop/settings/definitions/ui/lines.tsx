import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import type { ChangedLine } from "../model/compare"

const atFirst = 8

export function Lines({ lines }: { lines: readonly ChangedLine[] }) {
  const [isWhole, setWhole] = useState(false)
  const shown = isWhole || lines.length <= atFirst + 2 ? lines : lines.slice(0, atFirst)
  return (
    <div className="defs-diff">
      {shown.map(({ sign, line }, at) => (
        <p key={at} data-sign={sign}>
          <span aria-label={sign === "+" ? "Added" : "Removed"}>
            {sign === "+" ? "+" : "−"}
          </span>
          <span>{line}</span>
        </p>
      ))}
      {shown.length < lines.length ? (
        <Button variant="ghost" size="28" onClick={() => setWhole(true)}>
          Show all {lines.length} changed lines
        </Button>
      ) : null}
    </div>
  )
}
