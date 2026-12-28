import * as React from "react"
import { createRoot } from "react-dom/client"
import { GradientSurface } from "@nessa-ui/react/gradient-surface"
import { RandomAvatar, type RandomAvatarTone } from "@nessa-ui/react/random-avatar"

import {
  AGENT_HUES,
  AGENT_ICON_TONE,
  AGENT_ICON_WASH,
  AGENT_SEED,
} from "./conversation/model"
import "./styles.css"

const FEATHER = "radial-gradient(circle, #000 62%, rgba(0,0,0,0.55) 84%, transparent 97%)"
const SOFT_FEATHER =
  "radial-gradient(circle, #000 34%, rgba(0,0,0,0.6) 62%, rgba(0,0,0,0.2) 84%, transparent 96%)"

const palettes = {
  blush: AGENT_ICON_WASH,
  sorbet: ["#b3a2e2", "#cdb4ee", "#f0bcae", "#f7ab5e"],
  haze: ["#8fa6e8", "#bda5ea", "#f2ab8e", "#fbb26c"],
  dawn: ["#c9bce9", "#dcc8f0", "#f6d0bd", "#fbc38a"],
} as const

type Palette = keyof typeof palettes

const blends = {
  painted: {
    mixBlendMode: "multiply",
    maskImage: FEATHER,
    WebkitMaskImage: FEATHER,
  },
  "painted, softer": {
    mixBlendMode: "multiply",
    maskImage: SOFT_FEATHER,
    WebkitMaskImage: SOFT_FEATHER,
  },
  "painted, unfeathered": { mixBlendMode: "multiply" },
  "disc, feathered": {
    maskImage: FEATHER,
    WebkitMaskImage: FEATHER,
  },
} as const satisfies Record<string, React.CSSProperties>

type Blend = keyof typeof blends

function Icon({
  palette,
  size,
  grain = 1.2,
  blend = "painted",
  tone = AGENT_ICON_TONE,
  scale = 0.62,
}: {
  palette: Palette
  size: number
  grain?: number
  blend?: Blend
  tone?: RandomAvatarTone
  scale?: number
}) {
  return (
    <GradientSurface
      colors={palettes[palette]}
      pattern="none"
      grain={grain}
      className="rounded-[22.5%] shadow-lg ring-1 ring-black/5"
      style={{ width: size, height: size }}
    >
      <div className="grid h-full place-items-center">
        <RandomAvatar
          seed={AGENT_SEED}
          hues={AGENT_HUES}
          tone={tone}
          ground="paper"
          className="rounded-full"
          style={{
            width: size * scale,
            height: size * scale,
            ...blends[blend],
          }}
        />
      </div>
    </GradientSurface>
  )
}

function Sizes({ palette }: { palette: Palette }) {
  return (
    <div className="flex items-end gap-3">
      <Icon palette={palette} size={128} />
      <Icon palette={palette} size={64} />
      <div className="flex items-center gap-2 rounded bg-[#2b6cb0] px-2 py-1">
        <Icon palette={palette} size={16} />
        <Icon palette={palette} size={20} />
      </div>
    </div>
  )
}

function Preview() {
  return (
    <div className="h-full overflow-auto bg-background p-6">
      <header className="mb-6">
        <h1 className="nessa-text-4 font-medium text-foreground">
          App icon — soft fluid systems
        </h1>
        <p className="nessa-text-2 mt-1 max-w-prose text-muted-foreground">
          The wash and the grain are the real <code>GradientSurface</code>; the disc is
          the same painting the transcript uses. See design.md.
        </p>
      </header>

      <section className="mb-10">
        <h2 className="nessa-text-3 mb-3 font-medium text-foreground">blush — shipped</h2>
        <div className="flex flex-wrap items-end gap-6">
          <Icon palette="blush" size={224} />
          <Sizes palette="blush" />
        </div>
      </section>

      <section className="mb-10">
        <h2 className="nessa-text-3 mb-1 font-medium text-foreground">
          How the painting meets the wash
        </h2>
        <p className="nessa-text-1 mb-3 max-w-prose text-muted-foreground">
          The component has no transparent ground, so the painting always arrives on a
          near-white circle. Multiplying drops that circle without touching the component
          — white is multiply&rsquo;s identity — and leaves only the pigment in the
          gradient. Shown large, and at 32px where thin paint can vanish altogether.
        </p>
        <div className="flex flex-wrap items-end gap-5">
          {(Object.keys(blends) as Blend[]).map((blend) => (
            <div key={blend} className="flex flex-col items-center gap-1.5">
              <Icon palette="blush" size={148} blend={blend} />
              <Icon palette="blush" size={32} blend={blend} />
              <span className="nessa-text-1 text-muted-foreground">{blend}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="mb-10">
        <h2 className="nessa-text-3 mb-1 font-medium text-foreground">Pigment</h2>
        <p className="nessa-text-1 mb-3 max-w-prose text-muted-foreground">
          Without the white circle behind it the paint has to carry on its own, so how
          dilute it is matters more than it did. The icon ships{" "}
          <code>{AGENT_ICON_TONE}</code> today.
        </p>
        <div className="flex flex-wrap items-end gap-4">
          {(["pastel", "soft", "vivid"] as const).map((tone) => (
            <div key={tone} className="flex flex-col items-center gap-1.5">
              <Icon palette="blush" size={148} tone={tone} />
              <Icon palette="blush" size={32} tone={tone} />
              <span className="nessa-text-1 text-muted-foreground">{tone}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="mb-10">
        <h2 className="nessa-text-3 mb-1 font-medium text-foreground">Grain</h2>
        <p className="nessa-text-1 mb-3 text-muted-foreground">
          None, shipped, and heavier — what keeps a large soft wash from reading as a
          screensaver.
        </p>
        <div className="flex flex-wrap items-end gap-4">
          {[0, 1.2, 2.4].map((grain) => (
            <div key={grain} className="flex flex-col items-center gap-1.5">
              <Icon palette="blush" size={128} grain={grain} />
              <span className="nessa-text-1 text-muted-foreground">grain {grain}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="mb-10">
        <h2 className="nessa-text-3 mb-1 font-medium text-foreground">
          The painting, as exported
        </h2>
        <p className="nessa-text-1 mb-3 max-w-plain text-muted-foreground">
          Seed <code>{AGENT_SEED}</code>, tone <code>{AGENT_ICON_TONE}</code>. This exact
          node becomes the icon&rsquo;s paint layer.
        </p>
        <RandomAvatar
          id="icon-painting"
          seed={AGENT_SEED}
          hues={AGENT_HUES}
          tone={AGENT_ICON_TONE}
          ground="paper"
          className="size-[148px] rounded-full"
        />
      </section>

      <section>
        <h2 className="nessa-text-3 mb-3 font-medium text-foreground">Not chosen</h2>
        <div className="flex flex-wrap gap-6">
          {(Object.keys(palettes) as Palette[])
            .filter((palette) => palette !== "blush")
            .map((palette) => (
              <div key={palette} className="flex flex-col items-center gap-1.5">
                <Icon palette={palette} size={128} />
                <span className="nessa-text-1 text-muted-foreground">{palette}</span>
              </div>
            ))}
        </div>
      </section>
    </div>
  )
}

const container = document.getElementById("root")
if (!container) throw new Error("missing #root")

createRoot(container).render(<Preview />)
