import {
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import type { ChangesViewProps } from "@nessa-ui/react/change-review"
import type { ChangedFile } from "../../workspace/model/changes"
import type { GithubPullItem } from "../model/github-issues-model"
import {
  guideOffer,
  guideAt,
  heldFor,
  guideSought,
  newerGuideSought,
  shownPullGuide,
  type GuideStep,
  type HeldGuide,
  type PullAt,
} from "../model/pull-guide"
import { GithubFeedContext } from "./github-issues-context"
import { useGithubFeedGateway } from "./use-github-feed-gateway"

const nothing = () => () => {}

interface Held extends HeldGuide {
  readonly working: boolean
  readonly failure: string | null
}

export function usePullGuide(
  { fullRepo, number }: GithubPullItem,
  read: PullAt | null,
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
  const head = read?.head
  const base = read?.base
  const at = useMemo(
    () => (head === undefined || base === undefined ? null : { head, base }),
    [head, base],
  )
  const working = work === "writing" || work === "asking"
  const awaitsGuide = useRef(working)

  useEffect(() => {
    if (at === null || !gateway?.readPullGuide) return
    if (working) awaitsGuide.current = true
    let left = false
    void gateway.readPullGuide(fullRepo, number, at).then((outcome) => {
      if (left) return
      setHeld((shown) => ({
        working,
        at,
        guide: outcome.ok ? outcome.guide : shown && guideAt(shown, at),
        failure: outcome.ok ? null : outcome.sentence,
      }))
      if (working || !outcome.ok || !awaitsGuide.current) return
      awaitsGuide.current = false
      if (outcome.guide.guide && !outcome.guide.current) readFilesAgain()
    })
    return () => {
      left = true
    }
  }, [gateway, fullRepo, number, at, working, attempt, readFilesAgain])

  const take = useCallback(
    (step: GuideStep) => {
      if (step === "write") setRefused(guides?.write(fullRepo, number) === false)
      else if (step === "openChat") guides?.openChat(fullRepo, number)
      else setAttempt((count) => count + 1)
    },
    [guides, fullRepo, number],
  )

  const guide = held && guideAt(held, at)
  const shown = shownPullGuide(guide, files)
  const offer =
    held && at && heldFor(held, at)
      ? guideOffer({
          held: guide,
          work: held.working && !working ? "writing" : work,
          failure: held.failure,
          refused,
          canWrite: guides !== undefined,
        })
      : guide?.guide
        ? newerGuideSought
        : guideSought
  return {
    guide: shown.guide,
    guideStale: shown.stale,
    ...(offer && {
      guideOffer: {
        ...(offer.title !== undefined && { title: offer.title }),
        message: offer.message,
        actions: (offer.actions ?? []).map(({ label, step }) => ({
          label,
          onPress: () => take(step),
        })),
      },
    }),
  }
}
