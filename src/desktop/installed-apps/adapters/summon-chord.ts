import { useEffect, useState } from "react"
import { loadShortcuts, parseAccelerator } from "../../../host"
import { summonAccelerator } from "../../../onboarding/model/summon-accelerator"
import { isMac } from "../../adapters/platform"
import type { Chord } from "../../model/keyboard"

export function acceleratorChord(keys: string, mac: boolean): Chord | undefined {
  const parsed = parseAccelerator(keys)
  if (!parsed || (parsed.meta && !mac) || !/^[a-z0-9]$/.test(parsed.key)) return undefined
  const command = parsed.cmdOrCtrl || parsed.meta
  return {
    code: `${/\d/.test(parsed.key) ? "Digit" : "Key"}${parsed.key.toUpperCase()}`,
    command,
    shift: parsed.shift,
    alt: parsed.alt,
    control: parsed.ctrl,
  }
}

async function readSummonChord(): Promise<Chord | undefined> {
  const loaded = await loadShortcuts()
  const keys = loaded ? summonAccelerator(loaded) : undefined
  return keys === undefined ? undefined : acceleratorChord(keys, isMac)
}

let asked: Promise<Chord | undefined> | undefined

export function useSummonChord(): Chord | undefined {
  const [chord, setChord] = useState<Chord>()
  useEffect(() => {
    let shown = true
    asked ??= readSummonChord().catch(() => undefined)
    void asked.then((read) => {
      if (shown) setChord(read)
    })
    return () => {
      shown = false
    }
  }, [])
  return chord
}
