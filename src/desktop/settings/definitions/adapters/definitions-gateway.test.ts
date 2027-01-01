import { answeringClient, losing, refusing } from "@nessa/client/testing"
import type { DefinitionFoundReady } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { definitionsGateway } from "./definitions-gateway"

const ref = { kind: "skill", name: "one" } as const
const done = { version: 2, latest: 2, inUse: 1, archived: false }
const what = { files: [{ path: "SKILL.md", text: "a" }], note: "", ifLatest: 1 }

function world(answers: Parameters<typeof answeringClient>[0]) {
  const { calls, asked } = answeringClient(answers)
  let ids = 0
  const requests: (string | undefined)[] = []
  const { definitions } = calls
  const save: typeof definitions.save = (params, options) => {
    requests.push(options?.requestId)
    return definitions.save(params, options)
  }
  const gateway = definitionsGateway({
    connected: async () => ({ definitions: { ...definitions, save } }),
    newId: () => `id-${++ids}`,
  })
  return { gateway, asked, requests }
}

const readyOne: DefinitionFoundReady = {
  name: "one",
  description: "Use it.",
  standing: "new",
  latest: 0,
  archived: false,
  fields: [],
  needs: [],
  leftOut: 0,
}

it("spec_defspage_001_every_page_of_the_list_is_read", async () => {
  const item = (name: string) => ({
    name,
    description: "",
    inUse: 1,
    latest: 1,
    archived: false,
    changedAtMs: 1,
    turns: 0,
  })
  const { gateway, asked } = world({
    "definitions.list": (params) =>
      (params as { after?: string }).after === undefined
        ? { items: [item("a"), item("b")], more: true }
        : { items: [item("c")], more: false },
  })
  const all = await gateway.list("skill")
  expect(all.map(({ kind, name }) => `${kind}/${name}`)).toEqual([
    "skill/a",
    "skill/b",
    "skill/c",
  ])
  expect(asked.map(({ params }) => params)).toEqual([
    { kind: "skill" },
    { kind: "skill", after: "b" },
  ])
})

it("spec_defspage_005_a_long_file_is_read_part_by_part", async () => {
  const { gateway } = world({
    "definitions.readFile": (params) => {
      const from = (params as { from?: number }).from ?? 0
      return { text: `${from};`, bytes: 30, ...(from < 20 ? { next: from + 10 } : {}) }
    },
  })
  expect(await gateway.text(ref, 1, "SKILL.md")).toBe("0;10;20;")
})

it("spec_defspage_007_folders_that_could_not_be_read_are_told_once", async () => {
  const { gateway } = world({
    "definitions.listFound": (params) =>
      (params as { after?: string }).after === undefined
        ? {
            items: [
              {
                id: "claude/skill/one",
                kind: "skill",
                source: "claude",
                ready: readyOne,
              },
            ],
            more: true,
            unread: ["codex"],
          }
        : { items: [], more: false, unread: ["codex", "shared"] },
  })
  const found = await gateway.found()
  expect(found.addable.map(({ id }) => id)).toEqual(["claude/skill/one"])
  expect(found.unread).toEqual(["codex", "shared"])
})

it("spec_defspage_010_the_same_ask_after_no_answer_is_the_same_request", async () => {
  let answers = false
  const { gateway, requests } = world({
    "definitions.save": () => {
      if (!answers) throw losing()
      return done
    },
  })
  expect(await gateway.save(ref, what)).toEqual({ ok: false, why: "unanswered" })
  expect(await gateway.save(ref, { ...what, note: "other" })).toMatchObject({ ok: false })
  expect(await gateway.save(ref, { ...what, note: "other" })).toMatchObject({ ok: false })
  answers = true
  expect(await gateway.save(ref, { ...what, note: "other" })).toEqual({
    ok: true,
    now: done,
  })
  await gateway.save(ref, { ...what, note: "other" })
  expect(requests).toEqual(["id-1", "id-2", "id-2", "id-2", "id-3"])
})

it("spec_defspage_010_a_refusal_is_told_by_its_own_name", async () => {
  const { gateway } = world({
    "definitions.setInUse": () => {
      throw refusing("definition_changed")
    },
    "definitions.setArchived": () => {
      throw refusing("not_allowed")
    },
  })
  expect(await gateway.use(ref, 2, 1)).toEqual({ ok: false, why: "definition_changed" })
  expect(await gateway.putAway(ref, true)).toEqual({ ok: false, why: "not_allowed" })
})
