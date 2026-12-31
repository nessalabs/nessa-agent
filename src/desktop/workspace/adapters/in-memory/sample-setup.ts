import type { SetupSource } from "../../application/ports"
import type { ChatSetup } from "../../model/chat-setup"

type Seeds = Readonly<Record<string, ChatSetup>>

const commands = ["pnpm install --frozen-lockfile"]
const samples: Seeds = {
  "night-scene-4k": { state: "asks", commands },
  frost: { state: "running", commands },
  "tauri-bump": {
    state: "failed",
    commands,
    at: 0,
    trouble: "lock-file-old",
    said: 'ERR_PNPM_OUTDATED_LOCKFILE  Cannot install with "frozen-lockfile" because pnpm-lock.yaml is not up to date with package.json',
  },
}

export function sampleSetup(seeds: Seeds = samples): SetupSource {
  const setups = new Map(Object.entries(seeds))
  return {
    async read(sessionId) {
      return setups.get(sessionId) ?? null
    },
    async step(sessionId, step) {
      if (step.kind === "again") setups.set(sessionId, { state: "running", commands })
      else setups.delete(sessionId)
      return "done"
    },
  }
}
