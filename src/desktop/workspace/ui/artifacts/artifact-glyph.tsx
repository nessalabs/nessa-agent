import type { ArtifactKind } from "../../model/artifacts"
import { FileGlyph, look as lab } from "../../../icon-lab/icon-lab"

export function ArtifactGlyph({
  kind,
  className,
}: {
  kind: ArtifactKind
  className?: string
}) {
  if (lab) return <FileGlyph kind={kind} className={className} />
  return (
    <svg viewBox="0 0 20 20" fill="none" aria-hidden="true" className={className}>
      <path
        d="M5.5 2.75h6.1l3.65 3.65v9.6a1.25 1.25 0 0 1-1.25 1.25h-8.5A1.25 1.25 0 0 1 4.25 16V4a1.25 1.25 0 0 1 1.25-1.25Z"
        stroke="currentColor"
        strokeWidth="1.3"
        strokeLinejoin="round"
      />
      <path
        d="M11.5 2.9V5.6c0 .5.4.9.9.9h2.7"
        stroke="currentColor"
        strokeWidth="1.3"
        strokeLinejoin="round"
      />
      {kind === "page" ? (
        <path
          d="m8.4 10.2-1.6 1.55 1.6 1.55M11.6 10.2l1.6 1.55-1.6 1.55"
          stroke="currentColor"
          strokeWidth="1.3"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      ) : kind === "dashboard" ? (
        <path
          d="M7.5 14.5v-2.25M10 14.5V9.5M12.5 14.5v-3.5"
          stroke="currentColor"
          strokeWidth="1.3"
          strokeLinecap="round"
        />
      ) : kind === "file" ? null : (
        <path
          d="M7.25 9.5h5.5M7.25 12h5.5M7.25 14.5h3.25"
          stroke="currentColor"
          strokeWidth="1.3"
          strokeLinecap="round"
        />
      )}
    </svg>
  )
}
