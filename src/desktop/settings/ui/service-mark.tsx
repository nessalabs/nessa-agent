import type { ReactNode } from "react"
import nessaIcon from "../../../../src-tauri/icons/nessa-icon.svg"
import { tileOf } from "../../../agents/vendors/tiles"
import { MARKS, OPENAI_MARK } from "../../../agents/vendors/marks"
import { agentMarkId } from "../../../onboarding/ui/agent-mark"
import { agentName } from "../../workspace/model/workspace-index"
import { CloudFigure } from "../../clouds/ui/cloud-figure"
import { GithubMark } from "../../issues/ui/issue-glyphs"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { MarkTile } from "../../ui/mark-tile"
import "./service-mark.css"

type OwnMark =
  "nessa-cloud" | "github" | "openai" | "boat" | "agent37" | "modal" | "lambda"

export type Service = OwnMark | { readonly agent: string }

const DARK = "#1b1b1e"

interface Art {
  readonly tint?: string
  readonly art: ReactNode
}

function markPath(mark: string): string {
  return Object.hasOwn(MARKS, mark) ? (MARKS[mark]?.path ?? "") : ""
}

function agentArt(agent: string): Art {
  const mark = agentMarkId(agent)
  const path = mark === undefined ? "" : markPath(mark)
  return {
    tint: `linear-gradient(${tileOf(mark).stops.join(", ")})`,
    art: path ? <Mark path={path} /> : agentName(agent).charAt(0),
  }
}

const arts: Readonly<Record<OwnMark, Art>> = {
  "nessa-cloud": { art: <img src={nessaIcon} alt="" /> },
  github: { tint: "#181717", art: <GithubMark /> },
  openai: { tint: DARK, art: <Mark path={OPENAI_MARK.path} /> },
  boat: { art: <CloudFigure cloud="boat" /> },
  agent37: { art: <CloudFigure cloud="agent37" /> },
  modal: {
    tint: DARK,
    art: (
      <Mark
        path="M4.89 5.57 0 14.002l2.521 4.4h5.05l4.396-7.718 4.512 7.709 4.996.037L24 14.057l-4.857-8.452-5.073-.015-2.076 3.598L9.94 5.57Zm.837.729h3.787l1.845 3.252H7.572Zm9.189.021 3.803.012 4.228 7.355-3.736-.027zm-9.82.346L6.94 9.914l-4.209 7.389-1.892-3.3Zm9.187.014 4.297 7.343-1.892 3.282-4.3-7.344zm-6.713 3.6h3.79l-4.212 7.394H3.361Zm11.64 4.109 3.74.027-1.893 3.281-3.74-.027z"
        fill="#7fee64"
      />
    ),
  },
  lambda: {
    tint: DARK,
    art: (
      <Mark path="M2 2h20v20H2V2zm1.768 18.237h16.459V3.761H3.768v16.476zm3.515-14.91l3.479 6.176-3.871 7.154h2.493l2.58-4.883 2.747 4.883h2.54L9.82 5.324l-2.538.002z" />
    ),
  },
}

function Mark({ path, fill = "currentColor" }: { path: string; fill?: string }) {
  return (
    <svg viewBox="0 0 24 24" fillRule="evenodd">
      <path d={path} fill={fill} />
    </svg>
  )
}

export function ServiceMark({
  service,
  size = "md",
}: {
  service: Service
  size?: "md" | "xl"
}) {
  const { tint, art } =
    typeof service === "string" ? arts[service] : agentArt(service.agent)
  return (
    <span
      className="service-mark"
      data-service={typeof service === "string" ? service : service.agent}
      data-size={size}
    >
      <MarkTile size={size} tint={tint}>
        {art}
      </MarkTile>
    </span>
  )
}

export function GlyphMark({ icon }: { icon: DesktopIconRole }) {
  return (
    <MarkTile>
      <DesktopIcon name={icon} />
    </MarkTile>
  )
}
