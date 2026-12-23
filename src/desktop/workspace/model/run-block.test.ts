import { describe, expect, it } from "vitest"
import type { TerminalEntry } from "./terminal"
import {
  durationWords,
  latestRun,
  nextRunBox,
  runCommand,
  runEndWords,
  runLimitBytes,
  runnableFence,
  runRequestBase,
  runRequestId,
  type RunBox,
} from "./run-block"

const run = (over: Partial<TerminalEntry>): TerminalEntry => ({
  id: "t1",
  title: "ls",
  kind: "run",
  channelId: "gateway-conversations",
  conversationId: "c",
  requestId: "x",
  folder: "/w",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1000,
  state: "running",
  ...over,
})

describe("a shell fence", () => {
  it("runs for shell words only", () => {
    for (const word of ["bash", "sh", "shell", "zsh", "console", "BASH"])
      expect(runnableFence(word)).toBe(true)
    for (const word of [undefined, "ts", "python", "text"])
      expect(runnableFence(word)).toBe(false)
  })

  it("runs a console fence's $ lines only", () => {
    expect(runCommand("$ ls\nfile.txt\n$ pwd\n/w\n", "console")).toEqual({
      command: "ls\npwd",
    })
    expect(runCommand("file.txt\n", "console")).toEqual({ refused: "empty" })
  })

  it("runs the rest whole, trailing space dropped", () => {
    expect(runCommand("echo hi\necho there\n\n", "bash")).toEqual({
      command: "echo hi\necho there",
    })
  })

  it("refuses past the limit in bytes, not characters", () => {
    expect(runCommand("é".repeat(runLimitBytes / 2), "sh")).toHaveProperty("command")
    expect(runCommand("é".repeat(runLimitBytes / 2 + 1), "sh")).toEqual({
      refused: "too-long",
    })
  })
})

describe("a block's runs", () => {
  const base = runRequestBase("m1", 2, "3")
  it("finds the newest run of this block in this conversation only", () => {
    const terminals = {
      a: run({ id: "a", requestId: runRequestId(base, "1"), startedAtMs: 1 }),
      b: run({ id: "b", requestId: runRequestId(base, "2"), startedAtMs: 5 }),
      c: run({
        id: "c",
        requestId: runRequestId(runRequestBase("m1", 2, "31"), "1"),
        startedAtMs: 9,
      }),
      d: run({
        id: "d",
        requestId: runRequestId(base, "3"),
        startedAtMs: 9,
        conversationId: "o",
      }),
      e: run({
        id: "e",
        requestId: runRequestId(base, "4"),
        startedAtMs: 9,
        kind: "shell",
      }),
    }
    expect(latestRun(terminals, "c", base)?.id).toBe("b")
    expect(latestRun({}, "c", base)).toBeUndefined()
  })

  it("says how a run ended", () => {
    expect(runEndWords(run({}))).toBeUndefined()
    expect(runEndWords(run({ state: "exited", exitStatus: 0, endedAtMs: 2200 }))).toBe(
      "exit 0 · 1.2s",
    )
    expect(runEndWords(run({ state: "exited" }))).toBe("ended")
    expect(durationWords(42_000)).toBe("42s")
    expect(durationWords(185_000)).toBe("3m 5s")
  })
})

describe("the height of a run's output box", () => {
  const boxes: readonly RunBox[] = ["whole", "printed"]
  const either = [false, true]

  it("keeps its height when a watched run ends under the pointer", () => {
    const running = nextRunBox("printed", {
      running: true,
      shut: false,
      pointerInside: true,
    })
    const ended = nextRunBox(running, {
      running: false,
      shut: false,
      pointerInside: true,
    })
    const left = nextRunBox(ended, { running: false, shut: false, pointerInside: false })
    const back = nextRunBox(left, { running: false, shut: false, pointerInside: true })
    expect([running, ended, left, back]).toEqual(["whole", "whole", "printed", "printed"])
  })

  it("fits an ended run at once when the pointer is elsewhere", () => {
    expect(
      nextRunBox("whole", { running: false, shut: false, pointerInside: false }),
    ).toBe("printed")
  })

  it("opens a folded run at its printed rows", () => {
    for (const box of boxes)
      for (const pointerInside of either)
        for (const running of either)
          expect(nextRunBox(box, { running, shut: true, pointerInside })).toBe("printed")
  })

  it("settles in one step", () => {
    for (const box of boxes)
      for (const running of either)
        for (const shut of either)
          for (const pointerInside of either) {
            const now = { running, shut, pointerInside }
            const next = nextRunBox(box, now)
            expect(nextRunBox(next, now)).toBe(next)
          }
  })
})
