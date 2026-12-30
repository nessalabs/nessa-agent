import type { AgentsListDetailsResult } from "@nessa/client/internal"
import { useState } from "react"
import { createRoot } from "react-dom/client"
import described from "../../../protocol/defaults/agents-described.json"
import { ClockProvider } from "../../clock"
import { learnAgents } from "../../onboarding/model/onboarding"
import { catalogModels } from "../model/model-catalog"
import { Composer } from "../ui/composer"
import type { ComposerDictation } from "../ui/composer-dictation"
import { Home } from "../ui/home"
import { CallPill } from "../voice/pill/call-pill"
import { fixtureCatalog } from "../workspace/adapters/in-memory/fixture-catalog"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import "../styles.css"
import "../workspace/ui/panes/panes.css"
import "../workspace/ui/panes/conversation.css"

learnAgents(described as AgentsListDetailsResult)

const asked = new URLSearchParams(window.location.search)
const now = 1_700_000_000_000
const startedAt = now - 42_000
const models = catalogModels(fixtureCatalog)
const draft = "Look at the export button on Safari."
const said = "It does nothing when the report is long, and I think"
const long = Array.from({ length: 40 }, (_, at) => `${said} (${at + 1}).`).join(" ")

const acts = { press: () => {}, cancel: () => {}, undo: () => null }
const live = (
  settled: string,
  open: string,
  phase: "listening" | "finishing" = "listening",
): ComposerDictation => ({
  ...acts,
  phase,
  at: draft.length,
  heard: { settled, open },
  startedAt,
  level: () => 0.4,
  done: () => {},
})
const phases: Readonly<Record<string, ComposerDictation>> = {
  idle: { ...acts, phase: "idle" },
  asking: { ...acts, phase: "asking" },
  getting: { ...acts, phase: "getting", progress: 0.4 },
  elsewhere: {
    ...acts,
    phase: "elsewhere",
    title: "Quarterly totals",
    hears: true,
    goBack: () => {},
  },
  quiet: live("", ""),
  listening: live(said, "the download"),
  finishing: live(said, "the download", "finishing"),
  long: live(long, "the last words"),
}

const phase = asked.get("phase") ?? "listening"
const dictation = Object.hasOwn(phases, phase) ? phases[phase] : phases["idle"]
const typed = phase === "quiet" ? "" : draft

function Speaking() {
  const [text, setText] = useState(typed)
  const [page, setPage] = useState(false)
  const shared = {
    text,
    onTextChange: setText,
    onSend: () => {},
    model: models[0]
      ? { provider: models[0].provider, modelId: models[0].modelId }
      : undefined,
    models,
    dictation,
  }
  if (asked.get("place") === "home")
    return (
      <article className="workspace-pane h-screen" aria-label="New chat">
        <div className="workspace-pane-body">
          <div className="workspace-pane-home">
            <Home {...shared} />
          </div>
        </div>
      </article>
    )
  return (
    <article className="workspace-pane h-screen" aria-label="Export button">
      <div className="workspace-pane-body">
        <div className="flex-1" />
        <div className="px-4 pb-4">
          <Composer {...shared} page={page} onPageChange={setPage} />
        </div>
      </div>
    </article>
  )
}

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  <ClockProvider now={() => now} elapsed={() => 0}>
    {asked.get("place") === "pill" ? (
      <div className="call-pill-page" data-surface="call">
        <CallPill
          picture={{
            phase: "dictating",
            title: "Export button",
            microphoneOn: true,
            speakerOn: false,
          }}
          onPress={() => {}}
          onDrag={() => {}}
        />
      </div>
    ) : (
      <Speaking />
    )}
  </ClockProvider>,
)
