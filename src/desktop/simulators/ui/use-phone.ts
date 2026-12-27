import { useCallback, useEffect, useReducer, useRef } from "react"
import { useVisibilityPoll } from "../../../clock"
import type { SimulatorsSource } from "../application/ports"
import {
  isUnderWay,
  newPhoneSession,
  nextStep,
  phoneSession,
  phonesShown,
  type NextStep,
} from "../model/phone-session"
import type { Phone } from "../model/phones"
import { troubleOf } from "../model/words"

const lookSoonMs = 1_000
const lookMs = 4_000

export function usePhone({
  source,
  beside,
  onBeside,
  onTurnedOff,
}: {
  source: SimulatorsSource
  beside: string | undefined
  onBeside: (phone: Phone) => void
  onTurnedOff: (phoneId: string) => void
}) {
  const [session, tell] = useReducer(phoneSession, newPhoneSession)
  const shown = phonesShown(session, beside)

  const look = useCallback(async () => {
    const answer = await source.list()
    if (answer.ok) return tell({ type: "listed", listed: answer.value })
    tell({ type: "refused", why: answer.why === "denied" ? "denied" : "unanswered" })
  }, [source])
  useVisibilityPoll({
    enabled: true,
    immediate: true,
    mode: "after-settle",
    refreshOnFocus: true,
    intervalMs: isUnderWay(shown) ? lookSoonMs : lookMs,
    onPoll: look,
  })

  const attempt = useRef(0)
  const taken = useRef("")
  const take = async (step: NextStep) => {
    const own = attempt.current
    if (step.do === "install") tell({ type: "began", part: step.part })
    const answer = await (step.do === "install"
      ? source.install(step.part)
      : source.start(step.phoneId))
    await look()
    if (own !== attempt.current) return
    if (!answer.ok) tell({ type: "failed", words: troubleOf("start", answer) })
    else if (step.do === "start") tell({ type: "started" })
  }
  const step = nextStep(session, beside)
  const key = step
    ? `${attempt.current} ${step.do === "install" ? step.part : step.phoneId}`
    : ""
  const latest = useRef({ take, step, onBeside })
  latest.current = { take, step, onBeside }
  useEffect(() => {
    const { take, step } = latest.current
    if (!step || taken.current === key) return
    taken.current = key
    void take(step)
  }, [key])

  useEffect(() => tell({ type: "beside" }), [beside])

  const on = shown.kind === "phone" && shown.power === "on" ? shown.phone : undefined
  const onId = on?.phoneId
  const wasOn = useRef(on)
  wasOn.current = on
  const isBeside = useRef(beside)
  isBeside.current = beside
  useEffect(() => {
    if (wasOn.current && wasOn.current.phoneId !== isBeside.current)
      latest.current.onBeside(wasOn.current)
  }, [onId])

  return {
    shown,
    phones: session.listed?.phones ?? [],
    trouble: session.trouble,
    look,
    start: () => {
      attempt.current += 1
      tell({ type: "start" })
    },
    pick: (phoneId: string) => {
      attempt.current += 1
      tell({ type: "picked", phoneId })
    },
    stop: async (phoneId: string) => {
      attempt.current += 1
      tell({ type: "stop", phoneId })
      const answer = await source.stop(phoneId)
      await look()
      if (answer.ok) {
        tell({ type: "stopped" })
        onTurnedOff(phoneId)
      } else tell({ type: "failed", words: troubleOf("stop", answer) })
    },
    download: async () => {
      const answer = await source.install("system")
      if (!answer.ok) tell({ type: "failed", words: troubleOf("install", answer) })
      await look()
    },
    cancelDownload: async () => {
      const answer = await source.cancelInstall()
      if (!answer.ok) tell({ type: "failed", words: troubleOf("cancel", answer) })
      await look()
    },
    onTrouble: (words: string) => tell({ type: "failed", words }),
    onWorked: () => tell({ type: "worked" }),
  }
}
