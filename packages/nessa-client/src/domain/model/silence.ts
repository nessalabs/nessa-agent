export type Silence = { readonly quietSteps: number; readonly asked: boolean }

export type Quiet = "wait" | "ask" | "gone"

export const silenceStepMs = 5_000
const quietStepsBeforeAsking = 4
const quietStepsForAnAnswer = 3
const slowestBytesPerStep = 40_000

export const justHeard: Silence = { quietSteps: 0, asked: false }

export function stepSilence(
  silence: Silence,
  undeliveredBytes: number,
): { readonly silence: Silence; readonly quiet: Quiet } {
  const quietSteps = silence.quietSteps + 1
  if (!silence.asked)
    return quietSteps < quietStepsBeforeAsking
      ? { silence: { quietSteps, asked: false }, quiet: "wait" }
      : { silence: { quietSteps: 0, asked: true }, quiet: "ask" }
  const patience =
    quietStepsForAnAnswer + Math.floor(undeliveredBytes / slowestBytesPerStep)
  return {
    silence: { quietSteps, asked: true },
    quiet: quietSteps < patience ? "wait" : "gone",
  }
}
