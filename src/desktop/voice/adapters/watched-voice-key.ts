import type { VoiceKeyGateway, VoiceKeyOutcome } from "./voice-gateway"

export interface WatchedVoiceKey extends VoiceKeyGateway {
  known(): boolean | null
  missing(): void
}

export function watchedVoiceKey(gateway: VoiceKeyGateway): WatchedVoiceKey {
  let known: boolean | null = null
  let asked = 0
  const heard = async (
    question: Promise<VoiceKeyOutcome>,
    refusedMeans: "unknown" | "unchanged",
  ): Promise<VoiceKeyOutcome> => {
    const turn = ++asked
    const outcome = await question
    if (turn === asked) {
      if (outcome.kind === "read") known = outcome.keySaved
      else if (refusedMeans === "unknown") known = null
    }
    return outcome
  }
  return {
    read: () => heard(gateway.read(), "unknown"),
    save: (key) => heard(gateway.save(key), "unchanged"),
    forget: () => heard(gateway.forget(), "unchanged"),
    known: () => known,
    missing: () => {
      asked += 1
      known = false
    },
  }
}
