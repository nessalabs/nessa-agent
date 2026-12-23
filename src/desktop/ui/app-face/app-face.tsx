import { memo, useId, type CSSProperties } from "react"
import { agentMarkDrawing } from "../../../onboarding/ui/agent-mark"
import type { AgentId } from "../../../onboarding/model/onboarding"
import { DesktopIcon } from "../icons"
import { useProjectIcon } from "./project-icons"
import { AgentFace, look as lab } from "../../icon-lab/icon-lab"
import "./app-face.css"

export type FaceKind =
  | { readonly kind: "agent"; readonly agent: AgentId }
  | { readonly kind: "terminal" }
  | { readonly kind: "draft" }
  | { readonly kind: "newTab" }
  | { readonly kind: "app"; readonly name: string }
  | { readonly kind: "site"; readonly icon: string | null }
  | { readonly kind: "project"; readonly id: string; readonly name: string }

export function faceKey(face: FaceKind): string {
  if (face.kind === "agent") return `agent:${face.agent}`
  if (face.kind === "project") return `project:${face.id}`
  if (face.kind === "app") return `app:${face.name}`
  if (face.kind === "site") return `site:${face.icon ?? ""}`
  return face.kind
}

export function projectFace(id: string, name: string): FaceKind {
  return { kind: "project", id, name }
}

export function tileHeight(size: number): number {
  return Math.round(size * 0.8)
}

export function hueOf(name: string): number {
  let hash = 0
  for (const char of name) hash = (hash * 31 + char.charCodeAt(0)) % 360
  return hash
}

export const AppFace = memo(function AppFace({
  face,
  size = 18,
  working = false,
  look = "tile",
}: {
  face: FaceKind
  size?: number
  working?: boolean
  look?: "tile" | "bare"
}) {
  const style = {
    width: lab ? Math.round(size * 1.125) : Math.round(size * 1.36),
    height: lab ? Math.round(size * 1.125) : size,
    borderRadius: Math.round(size * 0.3),
    fontSize: Math.round(size * 0.56),
  }
  const live = working || undefined
  const glyph = { width: Math.round(size * 0.62), height: Math.round(size * 0.62) }
  const icon = useProjectIcon(face.kind === "project" ? face.id : undefined)?.src
  const shade = useId()
  if (face.kind === "project" && look === "bare")
    return icon ? (
      <img
        className="app-face"
        data-look="bare"
        data-face="image"
        src={icon}
        alt=""
        draggable={false}
      />
    ) : (
      <span className="app-face" data-look="bare" data-face="monogram" aria-hidden="true">
        {face.name.slice(0, 1).toUpperCase()}
      </span>
    )
  if (face.kind === "project" || face.kind === "app") {
    if (icon)
      return (
        <span
          className="app-face"
          role="img"
          aria-hidden="true"
          data-face="image"
          data-working={live}
          style={style}
        >
          <img
            src={icon}
            alt=""
            draggable={false}
            style={{
              width: "100%",
              height: "100%",
              objectFit: "cover",
              transform: "scale(1.15)",
            }}
          />
        </span>
      )
    return (
      <span
        className="app-face"
        role="img"
        aria-hidden="true"
        data-face="monogram"
        data-working={live}
        style={{ ...style, "--face-hue": hueOf(face.name) } as CSSProperties}
      >
        {face.name.slice(0, 1).toUpperCase()}
      </span>
    )
  }
  if (face.kind === "site")
    return (
      <span
        className="app-face"
        role="img"
        aria-hidden="true"
        data-face="site"
        style={style}
      >
        {face.icon ? (
          <img src={face.icon} alt="" draggable={false} style={glyph} />
        ) : (
          <DesktopIcon name="site" size={glyph.width} />
        )}
      </span>
    )
  if (face.kind === "terminal")
    return (
      <span
        className="app-face"
        role="img"
        aria-hidden="true"
        data-face="terminal"
        style={style}
      >
        <svg
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
          style={glyph}
        >
          <path d="M3.5 4.5 7 8l-3.5 3.5M8.5 11.5h4" />
        </svg>
      </span>
    )
  if (face.kind === "newTab")
    return (
      <span
        className="app-face"
        role="img"
        aria-hidden="true"
        data-face="new-tab"
        style={style}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true" style={glyph}>
          <defs>
            <radialGradient id={shade} cx="0.36" cy="0.3" r="0.8">
              <stop offset="0" stopColor="currentColor" stopOpacity="1" />
              <stop offset="1" stopColor="currentColor" stopOpacity="0.78" />
            </radialGradient>
          </defs>
          <path
            d="M2.6 15.2C2.2 9.6 6.4 4.2 12 4.2s9.8 5.4 9.4 11c-.1 1.4-1.3 2.3-2.6 2-2.1-.5-4.4-.8-6.8-.8s-4.7.3-6.8.8c-1.3.3-2.5-.6-2.6-2Z"
            fill={`url(#${shade})`}
          />
        </svg>
      </span>
    )
  if (face.kind === "draft")
    return (
      <span
        className="app-face"
        role="img"
        aria-hidden="true"
        data-face="draft"
        style={style}
      >
        <DesktopIcon name="newSession" style={glyph} />
      </span>
    )
  if (lab) return <AgentFace agent={face.agent} size={size} working={working} />
  const drawing = agentMarkDrawing(face.agent)
  const tinted = drawing !== undefined && drawing.fill !== "currentColor"
  return (
    <span
      className="app-face"
      role="img"
      aria-hidden="true"
      data-face={tinted ? "tinted" : "plain"}
      data-agent={face.agent}
      style={tinted ? { ...style, background: drawing.fill } : style}
    >
      {drawing ? (
        <svg viewBox="0 0 24 24" fillRule="evenodd" aria-hidden="true" style={glyph}>
          <path d={drawing.path} fill="currentColor" />
        </svg>
      ) : (
        <span>{face.agent.slice(0, 1).toUpperCase()}</span>
      )}
    </span>
  )
})
