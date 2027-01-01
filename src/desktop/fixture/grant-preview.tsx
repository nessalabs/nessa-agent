import { useEffect, useState } from "react"
import { createRoot } from "react-dom/client"
import type { GuideStage, GuideTarget, GuideView } from "../../host"
import { pillPicture } from "../permissions/ui/drag-picture"
import { DropTarget, GuideCard } from "../permissions/ui/grant-guide"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../styles.css"

const STAGES: readonly GuideStage[] = ["waiting", "dragging", "dropped", "granted"]
const TARGETS: readonly GuideTarget[] = ["ready", "hot"]

const view = (
  stage: GuideStage,
  target: GuideTarget = "hidden",
  permission: GuideView["permission"] = "screen-recording",
): GuideView => ({
  attempt: 1,
  permission,
  stage,
  target,
  isPlaced: true,
})

function Card({ stage }: { stage: GuideStage }) {
  return (
    <div
      className="grant-page dark"
      data-surface="guide"
      style={{ width: 372, height: 108 }}
    >
      <GuideCard
        app="Nessa"
        view={view(stage)}
        paint={pillPicture}
        onDrag={() => {}}
        onClose={() => {}}
      />
    </div>
  )
}

function Live() {
  const [stage, setStage] = useState<GuideStage>("waiting")
  return (
    <div
      className="grant-page dark"
      data-surface="guide"
      style={{ width: 372, height: 108 }}
      onPointerUp={() => stage === "dragging" && setStage("waiting")}
    >
      <GuideCard
        app="Nessa"
        view={view(stage)}
        paint={pillPicture}
        onDrag={() => setStage("dragging")}
        onClose={() => setStage("waiting")}
      />
    </div>
  )
}

function Ghost() {
  const [src, setSrc] = useState<{ png: string; width: number } | null>(null)
  useEffect(() => {
    const chip = document.querySelector<HTMLElement>(
      "[data-grant-stage=waiting] .grant-chip",
    )
    const avatar = chip?.querySelector("img")
    if (!chip || !avatar) return
    const draw = () => {
      const picture = pillPicture(chip)
      if (picture) setSrc({ png: picture.png, width: picture.width })
    }
    if (avatar.complete) draw()
    else avatar.addEventListener("load", draw, { once: true })
  }, [])
  if (!src) return null
  return (
    <img
      data-grant-ghost
      alt="The picture the native drag carries"
      src={`data:image/png;base64,${src.png}`}
      style={{ width: src.width }}
    />
  )
}

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  <main
    aria-label="Permission guide states"
    style={{
      display: "grid",
      gap: 20,
      padding: 32,
      justifyItems: "start",
      minHeight: "100vh",
      boxSizing: "border-box",
      background: "linear-gradient(160deg, #2b3340, #1a1d24 60%, #14161b)",
    }}
  >
    {STAGES.map((stage) => (
      <section key={stage} data-grant-stage={stage}>
        <Card stage={stage} />
      </section>
    ))}
    <section data-grant-messages>
      <div
        className="grant-page dark"
        data-surface="guide"
        style={{ width: 372, height: 108 }}
      >
        <GuideCard
          app="Nessa"
          view={view("waiting", "hidden", "messages")}
          paint={pillPicture}
          onDrag={() => {}}
          onClose={() => {}}
        />
      </div>
    </section>
    <section data-grant-live style={{ display: "contents" }}>
      <Live />
    </section>
    <Ghost />
    {TARGETS.map((target) => (
      <section
        key={target}
        data-grant-target={target}
        className="grant-page dark"
        data-surface="target"
        style={{ width: 372, height: 140 }}
      >
        <DropTarget view={view("dragging", target)} />
      </section>
    ))}
  </main>,
)
