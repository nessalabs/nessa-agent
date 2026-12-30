import { DictationController } from "../../../dictation/application/dictation-controller"
import type { DictationDrafts, Hearing } from "../../../dictation/application/ports"
import { draftsAndBoxes, SpokenBoxes } from "../application/spoken-boxes"
import type { SpeechModelState } from "../../../dictation/model/dictation"
import { SHORTEST_PART } from "../../../dictation/model/sound"
import type { WindowDictation } from "../ui/dictation-context"

const noDrafts: DictationDrafts = {
  mark: (_, at) => ({ at, revision: null }),
  begin: () => false,
  speaking: () => null,
  end: () => {},
  cancel: () => {},
  onChange: () => () => {},
}

interface Said {
  readonly says?: string
  readonly model?: SpeechModelState
  readonly landed?: Promise<void>
  readonly isDeaf?: boolean
}

export function sampleHearing({
  says = "It is Monday, not Friday.",
  model = { kind: "ready" },
  landed = Promise.resolve(),
  isDeaf = false,
}: Said = {}): Hearing {
  const heard = { settled: says, open: "" }
  return {
    speech: {
      readModel: async () => ({ order: 1, state: model }),
      getModel: async () => ({ order: 2, state: model }),
      cancelModel: async () => {},
      onModel: () => () => {},
      open: async () => {},
      hear: () => (isDeaf ? Promise.reject(new Error("deaf")) : Promise.resolve(heard)),
      finish: () => landed.then(() => heard),
      stop: async () => {},
    },
    microphone: {
      open: async (_, { sound }) => {
        queueMicrotask(() => sound(new Int16Array(SHORTEST_PART), 0.4))
        return {
          finish: () => ({ isReleased: true, rest: Promise.resolve() }),
          close: () => {},
        }
      },
    },
  }
}

export function sampleDictation({
  drafts = noDrafts,
  ...said
}: Said & { readonly drafts?: DictationDrafts } = {}): WindowDictation & {
  readonly controller: DictationController
} {
  const boxes = new SpokenBoxes()
  let tokens = 0
  const controller = new DictationController({
    ...sampleHearing(said),
    drafts: draftsAndBoxes(drafts, boxes),
    timers: { now: () => 0, setTimeout: () => 0, clearTimeout: () => {} },
    newToken: () => `sample-${++tokens}`,
    tell: () => {},
  })
  return { controller, boxes, titleOf: (id) => boxes.find(id)?.name ?? null }
}
