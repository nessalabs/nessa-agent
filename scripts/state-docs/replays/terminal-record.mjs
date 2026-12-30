import { isDeepStrictEqual } from "node:util"
import { createCargoExampleBridge, createRustReplayAdapter } from "./rust-bridge.mjs"

const SPEC = "docs/state/tla/services/desktop/workspace/TerminalRecord.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/TerminalRecord.cfg"
const PACKAGE_NAME = "nessa-terminal-core"
const EXAMPLE_NAME = "tlc_replay"

export const TERMINAL_RECORD_FIELDS = [
  "step",
  "bound",
  "life",
  "pending",
  "audit",
  "noted",
  "title",
  "person",
  "file",
  "stop",
  "shown",
  "asked",
  "accepted",
  "resume",
  "savedTitle",
]

export function expectTerminalRecord(tla) {
  return {
    step: tla.step,
    bound: tla.bound,
    life: tla.life,
    pending: tla.pending,
    audit: tla.audit,
    noted: tla.noted,
    title: tla.title,
    person: tla.person,
    file: tla.file,
    stop: tla.stop,
    shown: tla.shown,
    asked: tla.asked,
    accepted: tla.accepted,
    resume: tla.resume,
    savedTitle: tla.savedTitle,
  }
}

export function inferTerminalRecordAction(prev, next) {
  if (prev.step === 0 && next.step === 1) return "BeginInventory"
  if (prev.step === 1 && next.step === 2) return "FinishInventory"
  if (prev.noted === "none" && next.noted === "queued") return "NoteExit"
  if (prev.noted === "queued" && next.noted === "applied") {
    return prev.life === "absent" ? "ApplySettledExit" : "ApplyExit"
  }
  if (prev.resume === "on" && next.resume === "off") return "ResumeOff"
  if (prev.resume === "off" && next.resume === "on") return "ResumeOn"
  if (prev.life !== "running" && next.life === "running") {
    return prev.life === "absent" && !prev.person ? "Open" : "Reconnect"
  }
  if (prev.life === "running" && next.life === "ended") return "EndMissing"
  if (prev.pending === "person" && next.life === "absent" && next.stop === "close") {
    return "SettleClose"
  }
  if (prev.pending !== "person" && next.pending === "person") {
    return "WriteIntent"
  }
  if (prev.pending === "person" && next.pending === "none" && next.stop === "refused") {
    return "RefuseClose"
  }
  if (prev.pending === "person" && next.pending === "none" && next.stop === "exit") {
    return "ReconcileEnded"
  }
  if (prev.title === "same" && next.title === "owed") return "WriteTitle"
  if (prev.title !== "adopted" && next.title === "adopted") return "Adopt"
  if (prev.pending === "title" && next.pending === "none") {
    if (prev.file === "kept" && next.file === "absent") {
      return !prev.person && prev.resume === "on" ? "ClearResumeTitle" : "ForgetSaved"
    }
    if (prev.title === "owed") return "SettleTitle"
    if (prev.title === "adopted") return "SettleAdopted"
  }
  if (!prev.asked && next.asked) return "AskLive"
  if (prev.asked && !next.asked) {
    const savedUpdated =
      prev.file === "kept" && prev.savedTitle !== "new" && next.savedTitle === "new"
    if (
      next.shown === "new" &&
      next.accepted &&
      (prev.shown !== "new" || !prev.accepted || savedUpdated)
    ) {
      return "AcceptLive"
    }
    return "RefuseLive"
  }
  if (prev.shown !== next.shown || prev.accepted !== next.accepted) {
    return "InventoryTitle"
  }
  if (prev.file === "absent" && next.file === "kept") return "SaveReport"
  if (
    prev.file === "kept" &&
    next.file === "kept" &&
    prev.savedTitle !== next.savedTitle
  ) {
    return "SaveReport"
  }
  if (prev.file === "kept" && next.file === "absent") {
    if (prev.pending === "person" && (prev.step !== 2 || prev.resume !== "on")) {
      return "RestoreFailed"
    }
    if (prev.title !== next.title) return "ForgetSaved"
    if (prev.step === 2 && prev.resume === "on") return "ClearResume"
    return "ForgetSaved"
  }
  if (isDeepStrictEqual(prev, next)) {
    if (prev.pending === "person") return "CloseUnknown"
    if (prev.pending === "title") return "RenameUnknown"
    return "Noop"
  }
  throw new Error(`Unmapped TerminalRecord transition: ${JSON.stringify({ prev, next })}`)
}

function buildNegativeControls(observe) {
  return [
    {
      name: "close-audited-as-helper",
      description:
        "Audits a person-initiated close as the helper instead of the person, breaking PersonSettled and PersonAuditHeld.",
      observe: (impl) => {
        const obs = observe(impl)
        return obs.person && obs.audit === "person" ? { ...obs, audit: "helper" } : obs
      },
    },
    {
      name: "unsaved-title-shown-before-accept",
      description:
        "Shows the new unsaved title while still waiting for helper acceptance, breaking LiveTitleAfterAccept.",
      observe: (impl) => {
        const obs = observe(impl)
        return obs.asked && !obs.accepted && obs.shown === "old"
          ? { ...obs, shown: "new" }
          : obs
      },
    },
    {
      name: "resume-off-keeps-saved-file",
      description:
        "Retains the saved file after resume is turned off, breaking NoSaveWhileOff.",
      observe: (impl) => {
        const obs = observe(impl)
        return obs.resume === "off" && obs.file === "absent"
          ? { ...obs, file: "kept" }
          : obs
      },
    },
    {
      name: "drop-applied-exit",
      description:
        "Drops a queued exit instead of marking the bound row ended, breaking NoDroppedExit.",
      observe: (impl) => {
        const obs = observe(impl)
        return obs.noted === "applied" && obs.life === "ended"
          ? { ...obs, life: "running" }
          : obs
      },
    },
  ]
}

export function createTerminalRecordReplay({ bridge } = {}) {
  const activeBridge =
    bridge ??
    createCargoExampleBridge({
      packageName: PACKAGE_NAME,
      example: EXAMPLE_NAME,
    })
  const observe = (impl) => activeBridge.observe(impl)
  return createRustReplayAdapter({
    id: "desktop-terminal-record",
    name: "TerminalRecord",
    spec: SPEC,
    config: CONFIG,
    sources: ["crates/nessa-terminal-core/src/record.rs"],
    defaultSeed: 167101,
    defaultTraces: 40,
    bridge: activeBridge,
    inferAction: inferTerminalRecordAction,
    expect: expectTerminalRecord,
    observe,
    negativeControls: buildNegativeControls(observe),
  })
}

export const terminalRecordReplay = createTerminalRecordReplay()
