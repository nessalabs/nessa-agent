import { describe, expect, it } from "vitest"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { CopyState, CopyStates } from "../../cloud/model/copies"
import type { PublishedPages } from "../../publish/model/page"
import { copyReads, readLivePages, statesAtOnce } from "./place-reads"

const refs = (count: number): readonly ArtifactRef[] =>
  Array.from({ length: count }, (_, at) => ({ gatewayId: "a", artifactId: `x${at}` }))

function source() {
  const asked: (readonly ArtifactRef[])[] = []
  const answers: ((state: CopyState) => void)[] = []
  return {
    asked,
    answers,
    statesOf: (artifacts: readonly ArtifactRef[]) => {
      asked.push(artifacts)
      return new Promise<CopyStates>((resolve) =>
        answers.push((state) =>
          resolve(new Map(artifacts.map((each) => [artifactRefKey(each), state]))),
        ),
      )
    },
  }
}

describe("reading where artifacts are", () => {
  it("[LIBACT-006|test|only-new-rows] asks for at most a hundred at once, and only what it does not know", async () => {
    const from = source()
    let wanted = refs(statesAtOnce + 20)
    const reads = copyReads(from, () => wanted)
    const first = reads.read()
    expect(from.asked.map((each) => each.length)).toEqual([statesAtOnce, 20])
    from.answers.forEach((answer) => answer("copied"))
    expect((await first).size).toBe(statesAtOnce + 20)
    wanted = refs(statesAtOnce + 21)
    void reads.read()
    expect(from.asked[2]).toHaveLength(1)
  })

  it("[LIBACT-006|test|late-answer-after-a-change] never keeps an answer asked before a change", async () => {
    const from = source()
    const reads = copyReads(from, () => refs(1))
    const early = reads.read()
    reads.forget()
    from.answers[0]?.("only_here")
    await early
    const late = reads.read()
    from.answers[1]?.("copied")
    expect([...(await late).values()]).toEqual(["copied"])
  })

  it("[LIBACT-006|test|every-page] reads every page of published pages", async () => {
    const page = (artifactId: string) => ({
      state: "live",
      artifact: { gatewayId: "a", artifactId },
    })
    const answers = [{ pages: [page("x")], next: "1" }, { pages: [page("y")] }]
    const live = await readLivePages({
      pages: (after) =>
        Promise.resolve(answers[Number(after ?? 0)] as unknown as PublishedPages),
    })
    expect(live.size).toBe(2)
  })
})
