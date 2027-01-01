import { ChatComposerAction } from "@nessa-ui/react/chat-composer"
import { ChatComposerMarkdownEditor } from "@nessa-ui/react/chat-composer-markdown-editor"
import { PillComposer, PillComposerRow } from "@nessa-ui/react/pill-composer"
import { createRoot } from "react-dom/client"
import type { ApprovalModeChoice } from "../../conversation"
import { ClockProvider, monotonicElapsed } from "../../clock"
import { MessagePreview } from "./message-preview"
import { ChecksPreview } from "./checks-preview"
import { DrawingPreview } from "./drawing-preview"
import { KeptPagePreview } from "./kept-page-preview"
import { PagePreview } from "./page-preview"
import { AnsweredPreview } from "./answered-preview"
import { MissedPreview } from "./missed-preview"
import { ModelSwitchPreview } from "./model-switch-preview"
import { OpenCardsPreview } from "./open-cards-preview"
import { PlanPreview } from "./plan-preview"
import { QuotesPreview } from "./quotes-preview"
import { TimerPreview } from "./timer-preview"
import { PermissionPreview } from "./permission-preview"
import { QuestionPreview } from "./question-preview"
import { WeatherPreview } from "./weather-preview"
import { WorkPreview } from "./work-preview"
import { SAMPLE_NOW } from "./weather-samples"
import { PanelOwnerAsk } from "../ui/owner-ask"
import { ComposerTray } from "../ui/composer-tray"
import { WaveformIcon } from "../ui/waveform-icon"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"

const modes: readonly ApprovalModeChoice[] = [
  { id: "ask", name: "Ask", description: "Ask before each tool" },
  { id: "auto", name: "Auto", description: "Run safe tools" },
  { id: "full", name: "Full", description: "Run anything" },
]

const quiet = new URLSearchParams(window.location.search).has("quiet")
const ask = new URLSearchParams(window.location.search).get("ask")
const permission = new URLSearchParams(window.location.search).get("permission")
const question = new URLSearchParams(window.location.search).get("question")
const answered = new URLSearchParams(window.location.search).get("answered")
const missed = new URLSearchParams(window.location.search).get("missed")
const model = new URLSearchParams(window.location.search).get("model")
const timer = new URLSearchParams(window.location.search).get("timer")
const message = new URLSearchParams(window.location.search).get("message")
const page = new URLSearchParams(window.location.search).get("page")
const checks = new URLSearchParams(window.location.search).get("checks")
const weather = new URLSearchParams(window.location.search).get("weather")
const kept = new URLSearchParams(window.location.search).get("kept")
const quotes = new URLSearchParams(window.location.search).get("quotes")
const open = new URLSearchParams(window.location.search).get("open")
const work = new URLSearchParams(window.location.search).has("work")
const drawing = new URLSearchParams(window.location.search).has("drawing")
const plan = new URLSearchParams(window.location.search).get("plan")
if (new URLSearchParams(window.location.search).has("light"))
  document.documentElement.classList.remove("dark")

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
if (new URLSearchParams(window.location.search).has("layout")) {
  element.classList.add("nessa-panel")
  element.dataset.compositor = "layout"
}
createRoot(element).render(
  <main className="bg-background text-foreground flex min-h-screen flex-col justify-end p-4">
    {answered ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <AnsweredPreview name={answered} />
      </ClockProvider>
    ) : null}
    {missed ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <MissedPreview name={missed} />
      </ClockProvider>
    ) : null}
    {model ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <ModelSwitchPreview name={model} />
      </ClockProvider>
    ) : null}
    {message ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <MessagePreview name={message} />
      </ClockProvider>
    ) : null}
    {page ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <PagePreview name={page} />
      </ClockProvider>
    ) : null}
    {checks ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <ChecksPreview name={checks} />
      </ClockProvider>
    ) : null}
    {weather ? (
      <ClockProvider now={() => SAMPLE_NOW} elapsed={monotonicElapsed()}>
        <WeatherPreview name={weather} />
      </ClockProvider>
    ) : null}
    {kept ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <KeptPagePreview name={kept} />
      </ClockProvider>
    ) : null}
    {quotes ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <QuotesPreview name={quotes} />
      </ClockProvider>
    ) : null}
    {open ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <OpenCardsPreview name={open} />
      </ClockProvider>
    ) : null}
    {work ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <WorkPreview />
      </ClockProvider>
    ) : null}
    {drawing ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <DrawingPreview />
      </ClockProvider>
    ) : null}
    {plan ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <PlanPreview name={plan} />
      </ClockProvider>
    ) : null}
    {timer ? (
      <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
        <TimerPreview name={timer} />
      </ClockProvider>
    ) : null}
    <div className="nessa-composer -mx-4 -mb-3">
      {ask ? (
        <PanelOwnerAsk
          ask={{
            askId: "preview",
            question: "Retry failed payment events in place, or through a queue?",
            summary: "About 40 events a day fail while the database is busy.",
            choices: [
              {
                label: "Retry in place",
                consequence: "Tries three times, then logs it.",
                undo: "easy",
              },
              {
                label: "Add a retry queue",
                consequence: "Failed events wait and replay in order.",
                undo: "costly",
              },
            ],
            recommended: 1,
            reason: "A refund must not arrive before its charge.",
            ...(ask === "screening" ? { screeningDeadlineMs: 60_000 } : {}),
          }}
          submit={async () => "sent"}
        />
      ) : null}
      {question ? <QuestionPreview name={question} /> : null}
      <PillComposer hidden={question !== null} generating={false} onSubmit={() => {}}>
        {permission ? (
          <ClockProvider now={() => 0} elapsed={monotonicElapsed()}>
            <PermissionPreview name={permission} />
          </ClockProvider>
        ) : null}
        <PillComposerRow>
          <ComposerTray
            disabled={false}
            onChoose={() => {}}
            onSignOut={() => {}}
            onOpenNessa={() => {}}
            approval={quiet ? undefined : { mode: "ask", modes, onChange: () => {} }}
          />
          <ChatComposerMarkdownEditor
            placeholder={permission ? "Or say what to do instead" : "Ask me anything"}
            aria-label="Message"
          />
          <ChatComposerAction
            className="nessa-composer-control"
            aria-label="Start voice input"
            title="Start voice input"
          >
            <WaveformIcon className="size-[18px]" />
          </ChatComposerAction>
        </PillComposerRow>
      </PillComposer>
    </div>
  </main>,
)
