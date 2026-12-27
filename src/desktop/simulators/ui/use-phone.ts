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
  type Trouble,
} from "../model/phone-session"
import type { Phone } from "../model/phones"
import { troubleOf } from "../model/words"

const lookSoonMs = 1_000
const lookMs = 4_000

export function usePhone({
  source,
  isChatKnown,
  beside,
  onBeside,
  onTurnedOff,
}: {
  source: SimulatorsSource
  isChatKnown: boolean
  beside: string | undefined
  onBeside: (phone: Phone) => Promise<boolean>
  onTurnedOff: (phoneId: string) => void
}) {
  const [session, tell] = useReducer(phoneSession, newPhoneSession)
  const shown = phonesShown(session, beside)

  const lists = useRef({ asked: 0, oldest: 0 })
  const forgetLists = () => {
    lists.current.oldest = lists.current.asked + 1
  }
  const look = useCallback(async () => {
    const own = ++lists.current.asked
    const answer = await source.list()
    if (own < lists.current.oldest) return
    lists.current.oldest = own
    if (answer.ok) return tell({ type: "listed", listed: answer.value })
    tell({ type: "refused", why: answer.why === "denied" ? "denied" : "unanswered" })
  }, [source])
  useVisibilityPoll({
    enabled: isChatKnown,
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
    const isInstall = step.do === "install"
    tell(
      isInstall
        ? { type: "began", part: step.part }
        : { type: "chosen", phoneId: step.phoneId },
    )
    forgetLists()
    const answer = await (isInstall
      ? source.install(step.part)
      : source.start(step.phoneId))
    forgetLists()
    const isCurrent = own === attempt.current
    if (isCurrent && isInstall && answer.ok) tell({ type: "accepted" })
    await look()
    if (own !== attempt.current) return
    if (!answer.ok) tell({ type: "notStarted", trouble: troubleOf("start", answer) })
    else if (!isInstall) tell({ type: "started" })
  }
  const step = nextStep(session, beside)
  const key = step
    ? `${attempt.current} ${step.do === "install" ? step.part : "start"}`
    : ""
  const latest = useRef({ take, step, onBeside })
  latest.current = { take, step, onBeside }
  useEffect(() => {
    const { take, step } = latest.current
    if (!step || taken.current === key) return
    taken.current = key
    void take(step)
  }, [key])

  const standing = useRef(beside)
  useEffect(() => {
    standing.current = beside
    tell({ type: "beside" })
  }, [beside])

  const on = shown.kind === "phone" && shown.power === "on" ? shown.phone : undefined
  const onId = on?.phoneId
  const wasOn = useRef(on)
  wasOn.current = on
  const isBeside = useRef(beside)
  isBeside.current = beside
  useEffect(() => {
    const phone = wasOn.current
    if (!phone || phone.phoneId === standing.current) return
    standing.current = phone.phoneId
    void latest.current.onBeside(phone).then((isPut) => {
      if (isPut) return
      if (standing.current === phone.phoneId) standing.current = isBeside.current
      tell({
        type: "troubled",
        trouble: { words: "The phone couldn’t be put beside this chat" },
      })
    })
  }, [onId])

  const change = async (
    asked: "install" | "cancel",
    call: () => ReturnType<SimulatorsSource["cancelInstall"]>,
  ) => {
    forgetLists()
    const answer = await call()
    forgetLists()
    if (!answer.ok) tell({ type: "troubled", trouble: troubleOf(asked, answer) })
    await look()
  }

  return {
    shown,
    phones: session.listed?.phones ?? [],
    trouble: session.trouble,
    look,
    start: (phoneId: string | undefined) => {
      attempt.current += 1
      tell({ type: "start", ...(phoneId === undefined ? {} : { phoneId }) })
    },
    pick: (phoneId: string) => {
      attempt.current += 1
      tell({ type: "picked", phoneId })
    },
    stop: async (phoneId: string) => {
      attempt.current += 1
      tell({ type: "stop", phoneId })
      forgetLists()
      const answer = await source.stop(phoneId)
      forgetLists()
      await look()
      if (!answer.ok)
        return tell({ type: "stopped", phoneId, trouble: troubleOf("stop", answer) })
      tell({ type: "stopped", phoneId })
      if (standing.current === phoneId) onTurnedOff(phoneId)
    },
    download: () => change("install", () => source.install("system")),
    cancelDownload: () => change("cancel", () => source.cancelInstall()),
    onTrouble: (trouble: Trouble) => tell({ type: "troubled", trouble }),
    onWorked: () => tell({ type: "worked" }),
  }
}
