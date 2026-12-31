import {
  createLivePage,
  readHeldWork,
  takeBackWork,
  workToHold,
  type DrawAnswer,
  type LivePage,
  type MessageEdits,
  type PageHost,
} from "../conversation"
import {
  beginPanelWatch,
  keepPanelWork,
  onPanelAsk,
  panelAnswers,
  panelPageDraw,
  panelPageGone,
  panelPageTry,
  panelWorkIsBack,
  type PanelHandoff,
} from "../host"
import type { AppStore } from "../store"

const TOO_LARGE = "too_large"
const LONGEST_START_MS = 2_000

const ignored = (what: string) => (error: unknown) =>
  console.warn(`Panel pages: ${what}`, error)

const refusal = (error: unknown): DrawAnswer => {
  if (error === "stopped") return "stopped"
  return error === TOO_LARGE ? "full" : "refused"
}

const answeredWithin = <T>(answer: Promise<T>, ms: number): Promise<T> =>
  new Promise((resolve, reject) => {
    const late = setTimeout(
      () => reject(new Error("the host did not answer in time")),
      ms,
    )
    void answer.then(resolve, reject).finally(() => clearTimeout(late))
  })

export async function startPanelPages(
  store: AppStore,
  edits: MessageEdits,
): Promise<LivePage> {
  const begun = onPanelAsk((ask) => {
    void panelAnswers(ask).catch(ignored("the host did not hear the answer"))
  }).then(beginPanelWatch)
  const putBack = async (given: PanelHandoff) => {
    if (given.copy === null) return
    const held = readHeldWork(given.copy)
    if (held) {
      await store.dispatch(takeBackWork(held)).unwrap()
      edits.restore(held.edits)
    }
    void panelWorkIsBack(given.window).catch(ignored("the host keeps the old copy"))
  }
  const given = await answeredWithin(begun, LONGEST_START_MS).catch((late: unknown) => {
    void begun.then(putBack).catch(ignored("the typed words did not come back"))
    throw late
  })
  await putBack(given)

  const from = given.window
  let watched = 0
  let number = 0
  let kept = ""
  let isDue = false
  const copyNow = () => JSON.stringify(store.dispatch(workToHold(edits.held())))
  const keep = () => {
    isDue = false
    if (watched === 0) return
    const copy = copyNow()
    if (copy === kept) return
    kept = copy
    const mount = watched
    void keepPanelWork(from, ++number, copy).catch((error: unknown) => {
      ignored("a copy was not kept")(error)
      if (error === TOO_LARGE) live.full(mount)
    })
  }
  const changed = () => {
    if (watched === 0 || isDue) return
    isDue = true
    queueMicrotask(keep)
  }
  store.subscribe(changed)
  edits.subscribe(changed)

  const sayGone = (mount: number) =>
    void panelPageGone(from, mount, number).catch(ignored("a page left unheard"))

  const host: PageHost = {
    draw: async (mount, name) => {
      watched = mount
      kept = copyNow()
      try {
        await panelPageDraw({ from, mount, name, number: ++number, copy: kept })
        return "drawn"
      } catch (error) {
        if (watched === mount) watched = 0
        sayGone(mount)
        return refusal(error)
      }
    },
    gone: (mount) => {
      if (watched === mount) watched = 0
      sayGone(mount)
    },
    tryAgain: (name) => {
      void panelPageTry(from, name).catch(ignored("a page cannot be tried again"))
    },
  }
  const live = createLivePage(host, given.stopped)
  return live
}
