import type { ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { refusalWords } from "../model/words"
import type { Read } from "./use-latest"

export function ReadPage<T>({
  read,
  children,
}: {
  read: Read<T>
  children: (value: T) => ReactNode
}) {
  const { value, refused, again } = read
  if (value === undefined)
    return refused === null ? (
      <p className="scorecard-note scorecard-looking" role="status">
        Looking
      </p>
    ) : (
      <div className="scorecard-refused" role="alert">
        <EmptyState
          title="Can’t show the scorecard"
          description={refusalWords[refused]}
          action={
            refused === "unanswered" ? (
              <Button type="button" variant="tinted" size="sm" onClick={again}>
                Try again
              </Button>
            ) : undefined
          }
        />
      </div>
    )
  return (
    <>
      {refused !== null ? (
        <p className="scorecard-stale" role="alert">
          This may be out of date.{" "}
          <button type="button" onClick={again}>
            Try again
          </button>
        </p>
      ) : null}
      {children(value)}
    </>
  )
}
