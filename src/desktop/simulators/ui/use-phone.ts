import { useCallback, useEffect, useReducer, useRef } from "react"
import { useVisibilityPoll } from "../../../clock"
import type { SimulatorsSource } from "../application/ports"
import {
  isUnderWay,
  newPhoneSession,
  nextStep,
  onButUnready,
  phoneSession,
  phonesShown,
  standsBeside,
  type NextStep,
  type Trouble,
} from "../model/phone-session"
import type { Phone } from "../model/phones"
import { troubleOf } from "../model/words"
import { usePhoneList } from "./use-phone-list"

const lookSoonMs = 1_000
const lookMs = 4_000

async function attached(
  source: SimulatorsSource,
  { phoneId, isAlreadyOn }: Extract<NextStep, { do: "start" }>,
  onCameOn: () => void,
) {
  if (!isAlreadyOn) {
    const started = await source.start(phoneId)
    if (!started.ok) return started
    onCameOn()
  }
  return source.repair(phoneId)
}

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

  const lists = usePhoneList(source)
  const forgetLists = lists.forget
  const look = useCallback(async () => {
    const answer = await lists.ask()
    if (!answer) return
    if (answer.ok) return tell({ type: "listed", listed: answer.value })
    tell({ type: "refused", why: answer.why === "denied" ? "denied" : "unanswered" })
  }, [lists])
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
      : attached(source, step, () => {
          forgetLists()
          if (own === attempt.current) tell({ type: "cameOn" })
        }))
    forgetLists()
    const isCurrent = own === attempt.current
    if (isCurrent && isInstall && answer.ok) tell({ type: "accepted" })
    await look()
    if (own !== attempt.current) return
    if (!answer.ok) tell({ type: "notStarted", trouble: troubleOf("start", answer) })
    else if (!isInstall) tell({ type: "started" })
  }
  const unready = onButUnready(session, beside)
  useEffect(() => {
    if (unready === undefined) return
    attempt.current += 1
    tell({ type: "start", phoneId: unready, isAlreadyOn: true })
  }, [unready])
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

  useEffect(() => {
    tell({ type: "beside", ...(beside === undefined ? {} : { phoneId: beside }) })
  }, [beside])

  const on = shown.kind === "phone" && shown.power === "on" ? shown.phone : undefined
  const onId = on?.phoneId
  const shownId = useRef<string>(undefined)
  shownId.current = shown.kind === "phone" ? shown.phone?.phoneId : undefined
  const placement = useRef({ on, stands: beside })
  placement.current = { on, stands: standsBeside(session, beside) }
  useEffect(() => {
    const { on: phone, stands } = placement.current
    if (!phone || phone.phoneId === stands) return
    const { phoneId } = phone
    tell({ type: "placing", phoneId })
    void latest.current.onBeside(phone).then((isPut) => {
      if (isPut) return
      const trouble = { words: "The phone couldn’t be put beside this chat" }
      tell({ type: "notPlaced", phoneId, trouble })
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
      onTurnedOff(phoneId)
    },
    download: () => change("install", () => source.install("system")),
    cancelDownload: () => change("cancel", () => source.cancelInstall()),
    onTrouble: (phoneId: string, trouble: Trouble) => {
      if (shownId.current === phoneId) tell({ type: "troubled", trouble, phoneId })
    },
    onWorked: (phoneId: string, isTouchOn: boolean) => {
      if (shownId.current === phoneId) tell({ type: "worked", isTouchOn })
    },
  }
}
