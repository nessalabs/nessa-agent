import { describe, expect, it } from "vitest"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { CopyState, CopyStates } from "../../cloud/model/copies"
import { placeReads, placesAtOnce } from "./place-reads"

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
    let wanted = refs(placesAtOnce + 20)
    const reads = placeReads(from.statesOf, () => wanted)
    const first = reads.read()
    expect(from.asked.map((each) => each.length)).toEqual([placesAtOnce, 20])
    from.answers.forEach((answer) => answer("copied"))
    expect((await first).size).toBe(placesAtOnce + 20)
    wanted = refs(placesAtOnce + 21)
    void reads.read()
    expect(from.asked[2]).toHaveLength(1)
  })

  it("[LIBACT-006|test|only-new-rows] asks once for a row whose answer is still on its way", async () => {
    const from = source()
    let wanted = refs(1)
    const reads = placeReads(from.statesOf, () => wanted)
    const first = reads.read()
    wanted = refs(2)
    const second = reads.read()
    expect(from.asked).toEqual([[refs(2)[0]], [refs(2)[1]]])
    from.answers.forEach((answer) => answer("copied"))
    expect((await first).size).toBeGreaterThan(0)
    expect((await second).size).toBe(2)
  })

  it.each([
    ["later", () => Promise.reject(new Error("offline"))],
    [
      "at once",
      () => {
        throw new Error("offline")
      },
    ],
  ] as readonly (readonly [string, () => Promise<never>])[])(
    "[LIBACT-006|test|only-new-rows] asks again for a row whose read failed %s",
    async (_, failing) => {
      let asked = 0
      const reads = placeReads<CopyState>(
        () => {
          asked += 1
          return asked === 1 ? failing() : Promise.resolve(new Map())
        },
        () => refs(1),
      )
      await expect(reads.read()).rejects.toThrow("offline")
      await reads.read()
      expect(asked).toBe(2)
    },
  )

  it("[LIBACT-006|test|late-answer-after-a-change] never keeps an answer asked before a change", async () => {
    const from = source()
    const reads = placeReads(from.statesOf, () => refs(1))
    const early = reads.read()
    reads.forget()
    from.answers[0]?.("only_here")
    await early
    const late = reads.read()
    from.answers[1]?.("copied")
    expect([...(await late).values()]).toEqual(["copied"])
  })

  it("[LIBACT-006|test|asked-and-not-there] keeps that it asked, so nothing is asked twice", async () => {
    let asked = 0
    const reads = placeReads(
      () => {
        asked += 1
        return Promise.resolve(new Map<string, CopyState>())
      },
      () => refs(1),
    )
    expect([...(await reads.read()).values()]).toEqual([null])
    await reads.read()
    expect(asked).toBe(1)
  })

  it("deduplicates repeated artifact refs before sending a batch", async () => {
    const from = source()
    const [first, second] = refs(2)
    const reads = placeReads(from.statesOf, () => [first!, first!, second!, first!])
    const pending = reads.read()
    expect(from.asked).toEqual([[first, second]])
    from.answers.forEach((answer) => answer("copied"))
    expect((await pending).size).toBe(2)
  })
})
