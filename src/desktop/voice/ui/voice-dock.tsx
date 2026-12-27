import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { AGENT_HUES, AGENT_ICON_TONE, AGENT_SEED } from "../../../conversation"
import { IconButton } from "../../ui/icon-button"
import { VoiceKeyButton } from "../../settings/ui/voice-key-button"
import { useVaultUnlock } from "../../../vault"
import type { VoiceLine, VoiceSnapshot } from "../application/voice-controller"
import { useVoiceController, useVoiceSnapshot, useVoiceStart } from "./voice-context"
import { VoiceGlow } from "./voice-glow"
import "./voice.css"

export const SHOWN_LINES = 3

export function voiceStatus(snapshot: VoiceSnapshot, agentName?: string): string {
  switch (snapshot.phase) {
    case "connecting":
      return "Connecting…"
    case "listening":
      return snapshot.microphoneOn ? "Listening" : "Microphone off"
    case "working":
      return agentName ? `${agentName} is working…` : "Working…"
    case "speaking":
      return "Speaking"
    case "paused":
      return "Paused"
    case "failed":
    case "dropped":
      return snapshot.notice ?? ""
    case "idle":
      return ""
  }
}

export interface ShownLine extends VoiceLine {
  readonly live: boolean
}

export function voiceLines(snapshot: VoiceSnapshot): ShownLine[] {
  const lines: ShownLine[] = snapshot.transcript.map((line) => ({ ...line, live: false }))
  const saying = snapshot.saying.trim()
  if (snapshot.phase === "speaking" && saying)
    lines.push({ who: "voice", text: saying, live: true })
  const hearing = snapshot.hearing.trim()
  if (hearing && snapshot.phase !== "connecting")
    lines.push({ who: "person", text: hearing, live: true })
  return lines
}

export function VoiceDock({
  sessionId,
  agent,
  agentName,
}: {
  sessionId: string
  agent?: string
  agentName?: string
}) {
  const controller = useVoiceController()
  const snapshot = useVoiceSnapshot()
  const start = useVoiceStart()
  useEffect(() => controller?.show(sessionId), [controller, sessionId])
  const unlock = useVaultUnlock()
  const levels = useCallback(
    () => controller?.levels() ?? { input: 0, output: 0 },
    [controller],
  )
  const [open, setOpen] = useState(false)
  const mine = snapshot?.sessionId === sessionId ? snapshot : undefined
  if (!controller || !mine || mine.phase === "idle") return null
  const ended = mine.phase === "failed" || mine.phase === "dropped"
  const status = voiceStatus(mine, agentName)
  return (
    <div className="voice-dock" data-phase={mine.phase} data-agent={agent ?? "none"}>
      {ended ? null : (
        <VoiceGlow phase={mine.phase} microphoneOn={mine.microphoneOn} levels={levels} />
      )}
      <section
        className="voice-tab"
        aria-label="Voice call"
        data-open={open && !ended ? "" : undefined}
        data-ended={ended ? "" : undefined}
      >
        <div className="voice-tab-head">
          <RandomAvatar
            seed={AGENT_SEED}
            hues={AGENT_HUES}
            tone={AGENT_ICON_TONE}
            ground="paper"
            className="voice-tab-avatar"
            aria-hidden="true"
          />
          <span
            className="voice-tab-status"
            role="status"
            data-notice-fix={ended ? (mine.fix ?? "none") : undefined}
          >
            {status}
          </span>
          {ended ? (
            <>
              {mine.fix === "unlock" ? (
                <Button
                  variant="tinted"
                  shape="pill"
                  size="26"
                  className="voice-tab-fix"
                  data-voice-fix="unlock"
                  onClick={() => {
                    void unlock().then((unlocked) => {
                      if (unlocked) start?.(sessionId)
                    })
                  }}
                >
                  Unlock
                </Button>
              ) : mine.fix === "key" ? (
                <VoiceKeyButton
                  className="voice-tab-fix"
                  onSaved={() => void controller.start(sessionId)}
                >
                  Add key
                </VoiceKeyButton>
              ) : mine.phase === "dropped" ? (
                <Button
                  variant="tinted"
                  shape="pill"
                  size="26"
                  className="voice-tab-fix"
                  data-voice-fix="again"
                  onClick={() => start?.(sessionId)}
                >
                  Call again
                </Button>
              ) : null}
              <IconButton
                icon="close"
                label="Dismiss"
                size="sm"
                shape="pill"
                tone="faint"
                className="voice-tab-close"
                data-voice-dismiss
                onClick={() => controller.dismiss()}
              />
            </>
          ) : (
            <>
              <IconButton
                icon={mine.microphoneOn ? "microphone" : "microphoneOff"}
                label={mine.microphoneOn ? "Mute microphone" : "Unmute microphone"}
                size="sm"
                shape="pill"
                className="voice-tab-switch"
                aria-pressed={!mine.microphoneOn}
                onClick={() => controller.setMicrophone(!mine.microphoneOn)}
              />
              <IconButton
                icon={mine.speakerOn ? "speaker" : "speakerOff"}
                label={mine.speakerOn ? "Mute voice" : "Unmute voice"}
                size="sm"
                shape="pill"
                className="voice-tab-switch"
                aria-pressed={!mine.speakerOn}
                onClick={() => controller.setSpeaker(!mine.speakerOn)}
              />
              <IconButton
                icon={mine.phase === "paused" ? "resume" : "pause"}
                label={mine.phase === "paused" ? "Resume call" : "Pause call"}
                size="sm"
                shape="pill"
                className="voice-tab-switch"
                aria-pressed={mine.phase === "paused"}
                onClick={() =>
                  mine.phase === "paused" ? void controller.resume() : controller.pause()
                }
              />
              <IconButton
                icon={open ? "restore" : "maximize"}
                label={open ? "Hide transcript" : "Show transcript"}
                size="sm"
                shape="pill"
                className="voice-tab-switch"
                aria-expanded={open}
                data-voice-transcript=""
                onClick={() => setOpen(!open)}
              />
              <IconButton
                icon="close"
                label="End call"
                size="sm"
                shape="pill"
                className="voice-tab-end"
                onClick={() => controller.end()}
              />
            </>
          )}
        </div>
        {ended ? null : (
          <VoiceWords key={open ? "open" : "closed"} snapshot={mine} open={open} />
        )}
      </section>
    </div>
  )
}

function VoiceWords({ snapshot, open }: { snapshot: VoiceSnapshot; open: boolean }) {
  const lines = voiceLines(snapshot)
  const hint = snapshot.hint
  const shown = open ? lines : lines.slice(-(hint ? SHOWN_LINES - 1 : SHOWN_LINES))
  const box = useRef<HTMLDivElement>(null)
  const following = useRef(true)
  useLayoutEffect(() => {
    const element = box.current
    if (element && following.current) element.scrollTop = element.scrollHeight
  })
  return (
    <div
      ref={box}
      className="voice-tab-words"
      onScroll={(event) => {
        const element = event.currentTarget
        following.current =
          element.scrollHeight - element.scrollTop - element.clientHeight < 8
      }}
    >
      {shown.length === 0 && !hint ? (
        <p className="voice-tab-hint">Say something to start.</p>
      ) : null}
      {shown.map((line, at) => {
        const age = shown.length - 1 - at + (hint ? 1 : 0)
        return (
          <p
            key={lines.length - shown.length + at}
            className="voice-tab-line"
            data-who={line.who}
            data-age={open ? undefined : Math.min(age, 2)}
          >
            <span className="voice-tab-who">
              {line.who === "person" ? "You" : "Nessa"}
            </span>
            <span className="voice-tab-said">
              {line.live
                ? line.text.split(/(\s+)/).map((word, place) => (
                    <span key={place} className="voice-tab-word">
                      {word}
                    </span>
                  ))
                : line.text}
            </span>
          </p>
        )
      })}
      {hint ? (
        <p className="voice-tab-hint" data-voice-hint="">
          {hint}
        </p>
      ) : null}
    </div>
  )
}
