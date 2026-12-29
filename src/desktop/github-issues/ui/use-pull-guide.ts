import {
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import type { ChangesViewProps } from "@nessa-ui/react/change-review"
import type { ChangedFile } from "../../workspace/model/changes"
import type { GithubPullItem } from "../model/github-issues-model"
import {
  guideOffer,
  shownPullGuide,
  type GuideStep,
  type PullGuide,
} from "../model/pull-guide"
import { GithubFeedContext } from "./github-issues-context"
import { useGithubFeedGateway } from "./use-github-feed-gateway"

const nothing = () => () => {}

interface Held {
  readonly working: boolean
  readonly guide: PullGuide | null
  readonly failure: string | null
}

export function usePullGuide(
  { fullRepo, number }: GithubPullItem,
  head: string | null,
  files: readonly ChangedFile[],
  readFilesAgain: () => void,
): Pick<ChangesViewProps, "guide" | "guideStale" | "guideOffer"> {
  const gateway = useGithubFeedGateway()
  const { guides } = useContext(GithubFeedContext)
  const work = useSyncExternalStore(
    guides?.subscribe ?? nothing,
    () => guides?.work(fullRepo, number) ?? "none",
  )
  const [held, setHeld] = useState<Held | null>(null)
  const [refused, setRefused] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const working = work === "writing" || work === "asking"
  const wasWorking = useRef(working)

  useEffect(() => {
    if (head === null || !gateway?.readPullGuide) return
    const ended = wasWorking.current && !working
    wasWorking.current = working
    let left = false
    void gateway.readPullGuide(fullRepo, number, head).then((outcome) => {
      if (left) return
      setHeld((shown) => ({
        working,
        guide: outcome.ok ? outcome.guide : (shown?.guide ?? null),
        failure: outcome.ok ? null : outcome.sentence,
      }))
      if (ended && outcome.ok && outcome.guide.guide && !outcome.guide.current)
        readFilesAgain()
    })
    return () => {
      left = true
    }
  }, [gateway, fullRepo, number, head, working, attempt, readFilesAgain])

  const take = useCallback(
    (step: GuideStep) => {
      if (step === "write") setRefused(guides?.write(fullRepo, number) === false)
      else if (step === "openChat") guides?.openChat(fullRepo, number)
      else setAttempt((count) => count + 1)
    },
    [guides, fullRepo, number],
  )

  const shown = shownPullGuide(held?.guide ?? null, files)
  const offer = held
    ? guideOffer({
        held: held.guide,
        work: held.working && !working ? "writing" : work,
        failure: held.failure,
        refused,
        canWrite: guides !== undefined,
      })
    : { message: "Looking for a guide…" }
  const step = offer?.action?.step
  return {
    guide: shown.guide,
    guideStale: shown.stale,
    ...(offer && {
      guideOffer: {
        message: offer.message,
        ...(offer.action && {
          action: {
            label: offer.action.label,
            busy: step === undefined,
            onPress: () => {
              if (step) take(step)
            },
          },
        }),
      },
    }),
  }
}
