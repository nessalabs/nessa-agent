import { memo, type CSSProperties } from "react"
import { agentMarkDrawing } from "../../../onboarding/ui/agent-mark"
import type { AgentId } from "../../../onboarding/model/onboarding"
import { DesktopIcon } from "../../ui/icons"
import "./app-face.css"

export type FaceKind =
  | { readonly kind: "agent"; readonly agent: AgentId }
  | { readonly kind: "terminal" }
  | { readonly kind: "draft" }
  | { readonly kind: "project"; readonly name: string; readonly icon: string | null }

export function faceKey(face: FaceKind): string {
  if (face.kind === "agent") return `agent:${face.agent}`
  if (face.kind === "project") return `project:${face.name}`
  return face.kind
}

function hueOf(name: string): number {
  let hash = 0
  for (const char of name) hash = (hash * 31 + char.charCodeAt(0)) % 360
  return hash
}

export const AppFace = memo(function AppFace({
  face,
  size = 18,
  working = false,
}: {
  face: FaceKind
  size?: number
  working?: boolean
}) {
  const style = {
    width: Math.round(size * 1.36),
    height: size,
    borderRadius: Math.round(size * 0.3),
    fontSize: Math.round(size * 0.56),
  }
  const live = working || undefined
  if (face.kind === "project") {
    if (face.icon)
      return (
        <span className="app-face" data-face="image" data-working={live} style={style}>
          <img src={face.icon} alt="" draggable={false} />
        </span>
      )
    return (
      <span
        className="app-face"
        data-face="monogram"
        data-working={live}
        style={{ ...style, "--face-hue": hueOf(face.name) } as CSSProperties}
      >
        {face.name.slice(0, 1).toUpperCase()}
      </span>
    )
  }
  if (face.kind === "terminal")
    return (
      <span className="app-face" data-face="terminal" style={style}>
        <DesktopIcon name="terminal" />
      </span>
    )
  if (face.kind === "draft")
    return (
      <span className="app-face" data-face="draft" style={style}>
        <DesktopIcon name="newSession" />
      </span>
    )
  const drawing = agentMarkDrawing(face.agent)
  const tinted = drawing !== undefined && drawing.fill !== "currentColor"
  return (
    <span
      className="app-face"
      data-face={tinted ? "tinted" : "plain"}
      data-agent={face.agent}
      style={tinted ? { ...style, background: drawing.fill } : style}
    >
      {drawing ? (
        <svg viewBox="0 0 24 24" fillRule="evenodd" aria-hidden="true">
          <path d={drawing.path} fill="currentColor" />
        </svg>
      ) : (
        <span>{face.agent.slice(0, 1).toUpperCase()}</span>
      )}
    </span>
  )
})
