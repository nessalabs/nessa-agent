import { shownName, type Said } from "../model/said"

export function Saying({ said }: { said: Said }) {
  return (
    <>
      {said.map((part, index) =>
        typeof part === "string" ? (
          part
        ) : (
          <bdi key={index} data-target={part.target || undefined}>
            {shownName(part.name)}
          </bdi>
        ),
      )}
    </>
  )
}
