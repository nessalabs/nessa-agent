import { WorkspaceModelError } from "../../application/ports"
/**
 * Public model command ordering: a pick in an established chat is staged,
 * and the next send asks the source for it before the message goes, with
 * independent source frames and receipts.
 */
import { describe, expect, it, vi } from "vitest"
import { fakeSource, settle, summary, testStore, opus, astra } from "../../testing"
import { emptyTranscript } from "../../model/transcript"
import {
  chooseAccess,
  discardUnsent,
  changeModel,
  archiveSession,
  approve,
  stopTurn,
  followWorkspace,
  loadWorkspace,
  newSession,
  sendMessage,
  resendMessage,
  setComposerText,
} from "./commands"
import { workspaceActions } from "./slice"
import { modelChanging, modelRequesting, modelUnsettled } from "./model-commands"
import { selectNextModel, selectConfirmedAsk } from "./selectors"
import type { ModelReceipt, ModelAttempt, ModelSelection } from "../../model/model-choice"
import { agentChoice } from "../../../../onboarding/model/onboarding"

const next = { provider: opus.provider, modelId: "claude-sonnet-5" }
const receipt = (requestId: string): ModelReceipt => ({
  requestId,
  model: next.modelId,
  approvalMode: "ask",
  effect: "nextTurn",
})
async function ready() {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  return { source, store }
}
/** A control the source makes, saying the chat runs it before it answers. */
let revision = 1000
const reconciles =
  (source: ReturnType<typeof fakeSource>) =>
  async (
    sessionId: string,
    model: ModelSelection,
    id: ModelAttempt,
  ): Promise<ModelReceipt> => {
    source.emit({
      kind: "session",
      session: summary(sessionId, "desktop", 1000, "idle", {
        model: {
          provider: agentChoice(model.agent)!.description.catalogProvider,
          modelId: model.modelId,
        },
        revision: ++revision,
      }),
    })
    return { ...receipt(id.requestId), model: model.modelId }
  }
const asked = (source: ReturnType<typeof fakeSource>, method: string) =>
  source.calls.filter((call) => call[0] === method)
const send = (
  store: Awaited<ReturnType<typeof ready>>["store"],
  text: string,
  sessionId = "a",
) => store.dispatch(sendMessage({ sessionId, text, initiator: "person" }))

type Ready = Awaited<ReturnType<typeof ready>>
const retry = (store: Ready["store"], messageId: string) =>
  store.dispatch(resendMessage({ sessionId: "a", messageId, initiator: "person" }))
async function turn(
  source: Ready["source"],
  revision: number,
  running: boolean,
  agent?: string,
) {
  source.emit({
    kind: "transcript",
    transcript: {
      ...emptyTranscript("a"),
      revision,
      agent,
      model: agent === "codex" ? astra : opus,
      activity: running ? { label: "Working", since: 1 } : null,
    },
  })
  await settle()
}
describe("model choices", () => {
  it("keeps draft choices local and only stages a pick in an established chat", async () => {
    const { source, store } = await ready()
    const draft = store.dispatch(newSession())!
    store.dispatch(changeModel({ sessionId: draft, model: astra }))
    expect(selectNextModel(store.getState(), draft)).toEqual(astra)
    // Another provider's model: shown in the picker, asked of nobody.
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    expect(selectNextModel(store.getState(), "a")).toEqual(astra)
    expect(store.getState().workspace.sessions.a?.model).toEqual(opus)
    expect(asked(source, "setModel")).toHaveLength(0)
    expect(modelChanging(store.getState().workspace, "a")).toBe(false)
  })

  it("[MODEL-080|test|selection-matches-no-rpc] takes a staged pick back when the chat's own model is picked again", async () => {
    const { source, store } = await ready()
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    store.dispatch(changeModel({ sessionId: "a", model: { ...opus } }))
    expect(store.getState().workspace.stagedModels.a).toEqual(opus)
    expect(selectNextModel(store.getState(), "a")).toEqual(opus)
    expect(await send(store, "on the same agent")).toBe("sent")
    expect(asked(source, "setModel")).toHaveLength(0)
    expect(asked(source, "send")[0]?.[1]).toMatchObject({ model: opus })
    // The send that found nothing to change settles the pick.
    expect(store.getState().workspace.stagedModels.a).toBeUndefined()
  })

  it("applies the staged pick when the next message is sent, then sends on it", async () => {
    const { source, store } = await ready()
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    expect(await send(store, "switch now")).toBe("sent")
    expect(source.calls.map((call) => call[0]).filter((m) => m !== "subscribe")).toEqual(
      expect.arrayContaining(["setModel", "send"]),
    )
    const order = source.calls.map((call) => call[0])
    expect(order.indexOf("setModel")).toBeLessThan(order.indexOf("send"))
    expect(asked(source, "setModel")[0]).toEqual([
      "setModel",
      "a",
      { agent: "codex", modelId: astra.modelId },
      { requestId: expect.any(String), method: "switchAgent" },
      "person",
    ])
    expect(asked(source, "send")[0]?.[1]).toMatchObject({
      model: astra,
      text: "switch now",
    })
    // The send that made it settles the pick.
    await settle()
    expect(store.getState().workspace.stagedModels.a).toBeUndefined()
    expect(selectNextModel(store.getState(), "a")).toEqual(astra)
    expect(store.getState().workspace.modelChoices.a).toBeUndefined()
  })

  it("no longer stages a pick once made, so a later change elsewhere is not undone", async () => {
    const { source, store } = await ready()
    source.setModel = vi.fn(reconciles(source))
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "first on next")).toBe("sent")
    expect(store.getState().workspace.stagedModels.a).toBeUndefined()
    await turn(source, 3, false, "codex")
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 1000, "idle", { model: astra, revision: 5000 }),
    })
    await settle()
    expect(selectNextModel(store.getState(), "a")).toEqual(astra)
    expect(await send(store, "second")).toBe("sent")
    expect(source.setModel).toHaveBeenCalledTimes(1)
    expect(asked(source, "send").at(-1)?.[1]).toMatchObject({ model: astra })
  })

  it.each([
    ["full", ["ask"]],
    ["auto", ["ask", "auto"]],
  ] as const)(
    "confirms only Ask when switching from %s, even if another window changed access first",
    async (mode, modes) => {
      const { source, store } = await ready()
      await store.dispatch(chooseAccess({ sessionId: "a", mode, initiator: "person" }))
      expect(store.getState().workspace.transcripts.a?.access?.mode).toBe(mode)
      const made = reconciles(source)
      source.setModel = vi.fn(
        async (sessionId: string, model: ModelSelection, id: ModelAttempt) => {
          const transcript = store.getState().workspace.transcripts.a!
          source.emit({
            kind: "transcript",
            transcript: {
              ...transcript,
              access: { mode: "ask", modes },
              revision: transcript.revision + 1,
            },
          })
          return made(sessionId, model, id)
        },
      )
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
      expect(await send(store, "on the new model")).toBe("sent")
      expect(selectConfirmedAsk(store.getState(), "a")).toBe(true)
      expect(store.getState().workspace.confirmedAsk.a).toBe(true)
      await store.dispatch(
        chooseAccess({ sessionId: "a", mode: "ask", initiator: "person" }),
      )
      expect(selectConfirmedAsk(store.getState(), "a")).toBe(false)
    },
  )

  it("says nothing of access when the new model keeps it", async () => {
    const { source, store } = await ready()
    await store.dispatch(
      chooseAccess({ sessionId: "a", mode: "auto", initiator: "person" }),
    )
    const made = reconciles(source)
    source.setModel = vi.fn(
      async (sessionId: string, model: ModelSelection, id: ModelAttempt) => ({
        ...(await made(sessionId, model, id)),
        approvalMode: "auto" as const,
      }),
    )
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "kept")).toBe("sent")
    await settle()
    expect(selectConfirmedAsk(store.getState(), "a")).toBe(false)
    expect(store.getState().workspace.confirmedAsk.a).toBeUndefined()
  })

  it("marks the message not sent when the source refuses the change, and drops the pick", async () => {
    const { source, store } = await ready()
    source.refuse("setModel", "not-supported")
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    expect(await send(store, "held back")).toBe("refused")
    expect(asked(source, "send")).toHaveLength(0)
    const failed = store.getState().workspace.outbox.a![0]!
    expect(failed.delivery).toMatchObject({ state: "failed", reason: "not-supported" })
    expect(store.getState().workspace.modelChoices.a?.state).toBe("refused")
    source.refuse("setModel", undefined)
    expect(store.getState().workspace.stagedModels.a).toBeUndefined()
    expect(selectNextModel(store.getState(), "a")).toEqual(opus)
    expect(
      await store.dispatch(
        resendMessage({ sessionId: "a", messageId: failed.id, initiator: "person" }),
      ),
    ).toBe("sent")
    expect(asked(source, "setModel")).toHaveLength(2)
    expect(asked(source, "send")[0]?.[1]).toMatchObject({
      model: astra,
      text: "held back",
    })
  })

  it("keeps a pick not known to be made, and checks it on the next send", async () => {
    const { source, store } = await ready()
    source.setModel = async () => {
      throw new WorkspaceModelError("unavailable", true)
    }
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    expect(await send(store, "unknown")).toBe("unknown")
    expect(store.getState().workspace.stagedModels.a).toEqual(astra)
    source.setModel = vi.fn(reconciles(source))
    expect(await send(store, "checked")).toBe("sent")
    expect(source.setModel).toHaveBeenCalledWith(
      "a",
      { agent: "codex", modelId: astra.modelId },
      expect.objectContaining({ requestId: expect.any(String) }),
      "person",
    )
    expect(store.getState().workspace.stagedModels.a).toBeUndefined()
    expect(asked(source, "send").at(-1)?.[1]).toMatchObject({
      model: astra,
      text: "checked",
    })
  })

  it.each(["refusal", "receipt"])(
    "retires a model %s after the transcript confirms a pending retry",
    async (outcome) => {
      const { source, store } = await ready()
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
      source.refuse("send", "unavailable")
      source.setModel = async (_id, model, attempt) => ({
        ...receipt(attempt.requestId),
        model: model.modelId,
      })
      expect(await send(store, "original")).toBe("unknown")
      const [original] = store.getState().workspace.outbox.a
      source.refuse("send", undefined)
      source.emit({
        kind: "session",
        session: summary("a", "desktop", 1000, "idle", { revision: 2, model: astra }),
      })
      source.emit({
        kind: "session",
        session: summary("a", "desktop", 1000, "idle", { revision: 3, model: opus }),
      })
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
      let release: () => void = () => {
        throw new Error("no held model request")
      }
      source.setModel = async (_sessionId, model, requestId) => {
        await new Promise<void>((resolve) => {
          release = resolve
        })
        if (outcome === "refusal") throw new WorkspaceModelError("not-supported", false)
        return { ...receipt(requestId.requestId), model: model.modelId }
      }
      const pending = store.dispatch(
        resendMessage({
          sessionId: "a",
          messageId: original.id,
          initiator: "person",
        }),
      )
      expect(store.getState().workspace.modelChoices.a?.state).toBe("asking")
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: 7,
          messages: [{ ...original, delivery: undefined }],
        },
      })
      expect(store.getState().workspace.outbox.a).toBeUndefined()
      release()
      expect(await pending).toBe("not-asked")
      expect(store.getState().workspace.modelChoices.a).toBeUndefined()
      expect(store.getState().workspace.stagedModels.a).toEqual(astra)
      expect(asked(source, "send")).toHaveLength(1)
      source.setModel = reconciles(source)
      expect(await send(store, "next message")).toBe("sent")
      expect(asked(source, "send")).toHaveLength(2)
    },
  )

  it.each(["refusal", "receipt"])(
    "[MODEL-080|test|late-answer-dropped] does not settle an old model %s into a replacement",
    async (outcome) => {
      const { source, store } = await ready()
      let release: () => void = () => {
        throw new Error("no held model request")
      }
      source.setModel = vi.fn(async (_sessionId, model, requestId) => {
        await new Promise<void>((resolve) => {
          release = resolve
        })
        if (outcome === "refusal") throw new WorkspaceModelError("not-supported", false)
        return { ...receipt(requestId.requestId), model: model.modelId }
      })
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
      const pending = send(store, "old send")
      expect(source.setModel).toHaveBeenCalledTimes(1)
      store.dispatch(
        workspaceActions.sessionRemoved({
          sessionId: "a",
          revision: 2,
          draftId: "replacement",
        }),
      )
      store.dispatch(
        workspaceActions.updateReceived({
          update: {
            kind: "session",
            session: summary("a", "desktop", 800, "idle", { revision: 3, model: astra }),
          },
        }),
      )
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
      const replacementPick = store.getState().workspace.stagedModels.a
      expect(replacementPick).toEqual(astra)
      release()
      expect(await pending).toBe("not-asked")
      expect(store.getState().workspace.stagedModels.a).toBe(replacementPick)
      expect(store.getState().workspace.modelChoices.a).toBeUndefined()
      expect(asked(source, "send")).toHaveLength(0)
    },
  )

  it("clears what an earlier pick came to once another is made", async () => {
    const { source, store } = await ready()
    source.refuse("setModel", "not-supported")
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    await send(store, "refused switch")
    expect(store.getState().workspace.modelChoices.a?.state).toBe("refused")
    store.dispatch(changeModel({ sessionId: "a", model: opus }))
    expect(store.getState().workspace.modelChoices.a).toBeUndefined()
    expect(selectNextModel(store.getState(), "a")).toEqual(opus)
  })

  it("keeps a send behind a change on its way, and the text with it", async () => {
    const { source, store } = await ready()
    source.hold("setModel")
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    const first = send(store, "goes first")
    await settle()
    expect(modelChanging(store.getState().workspace, "a")).toBe(true)
    expect(modelRequesting(store.getState().workspace, "a")).toBe(true)
    store.dispatch(setComposerText({ sessionId: "a", text: "unsent draft" }))
    expect(await send(store, "unsent draft")).toBe("not-asked")
    expect(store.getState().workspace.composerText.a?.text).toBe("unsent draft")
    expect(asked(source, "send")).toHaveLength(0)
    await source.release("setModel")
    expect(await first).toBe("sent")
    expect(asked(source, "setModel")).toHaveLength(1)
  })

  it("submits the captured target on a receipt before its frame", async () => {
    const { source, store } = await ready()
    source.setModel = async (_id, _selection, attempt) => receipt(attempt.requestId)
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "first try")).toBe("sent")
    expect(store.getState().workspace.modelChoices.a).toBeUndefined()
    expect(modelUnsettled(store.getState().workspace, "a")).toBe(false)
    expect(asked(source, "send")[0]?.[1]).toMatchObject({
      selection: { agent: "claude", modelId: next.modelId },
    })
  })

  it("rejects a mismatched receipt without sending", async () => {
    const { source, store } = await ready()
    source.setModel = async () => receipt("wrong")
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "mismatch")).toBe("unknown")
    expect(store.getState().workspace.modelChoices.a?.state).toBe("unknown")
    expect(asked(source, "send")).toHaveLength(0)
  })

  it("asks for the shown model before a send while an uncertain change is unresolved", async () => {
    const { source, store } = await ready()
    source.setModel = async () => {
      throw new WorkspaceModelError("unavailable", true)
    }
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "uncertain")).toBe("unknown")
    // Taken back to the chat's own model: still checked before anything goes.
    store.dispatch(changeModel({ sessionId: "a", model: opus }))
    expect(store.getState().workspace.modelChoices.a?.state).toBe("unknown")
    source.setModel = vi.fn(reconciles(source))
    expect(modelUnsettled(store.getState().workspace, "a")).toBe(true)
    expect(await send(store, "checked first")).toBe("sent")
    expect(source.setModel).toHaveBeenCalledWith(
      "a",
      { agent: "claude", modelId: opus.modelId },
      expect.objectContaining({ requestId: expect.any(String) }),
      "person",
    )
    expect(asked(source, "send").at(-1)?.[1]).toMatchObject({
      model: opus,
      text: "checked first",
    })
  })

  it("[MODEL-080|test|retry-selection-changed-retargets] retries the entry after another window changes the agent between the receipt and submission", async () => {
    const { source, store } = await ready()
    source.refuse("send", "not-supported", {
      code: "selection_changed",
      message: "changed",
    })
    source.setModel = vi.fn(async (_id, _model, attempt) => {
      source.emit({
        kind: "session",
        session: summary("a", "desktop", 1000, "idle", { model: astra, revision: 3 }),
      })
      return receipt(attempt.requestId)
    })
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "raced")).toBe("refused")
    const [failed] = store.getState().workspace.outbox.a
    expect(failed.attempt).toBeUndefined()
    expect(store.getState().workspace.modelChoices.a?.state).toBe("superseded")
    source.refuse("send", undefined)
    expect(await retry(store, failed.id)).toBe("sent")
    const calls = vi.mocked(source.setModel).mock.calls
    expect(calls.map((call) => call[2].method)).toEqual(["setModel", "switchAgent"])
    expect(calls[0][2].requestId).not.toBe(calls[1][2].requestId)
    expect(
      asked(source, "send").map(
        (call) => (call[1] as { selection: ModelSelection }).selection,
      ),
    ).toEqual([failed.selection, failed.selection])
  })

  it.each([
    ["wrong session", { sessionId: "b" }],
    ["missing agent", { agent: undefined }],
    ["missing model", { model: undefined }],
    ["empty model ID", { model: { ...astra, modelId: "" } }],
  ] as const)(
    "keeps the personal Retry row on a fresh view with %s",
    async (_, invalid) => {
      const { source, store } = await ready()
      source.refuse("send", "not-supported", {
        code: "selection_changed",
        message: "stale",
      })
      expect(await send(store, "retry later")).toBe("refused")
      const [failed] = store.getState().workspace.outbox.a
      source.refuse("send", undefined)
      const submit = vi.spyOn(source, "send")
      const read = vi.spyOn(source, "transcript").mockResolvedValueOnce({
        ...emptyTranscript("a"),
        revision: 2,
        agent: "codex",
        model: astra,
        ...invalid,
      })
      expect(await retry(store, failed.id)).toBe("unknown")
      expect(read).toHaveBeenCalledWith("a", "fresh")
      expect(store.getState().workspace.outbox.a[0]).toBe(failed)
      expect(asked(source, "setModel")).toHaveLength(0)
      expect(submit).not.toHaveBeenCalled()
      await turn(source, 3, false, "claude")
      expect(await retry(store, failed.id)).toBe("sent")
      expect(asked(source, "send").at(-1)?.[1]).toMatchObject({
        messageId: failed.id,
        selection: failed.selection,
        text: "retry later",
      })
    },
  )

  it.each([
    ["missing agent", { agent: undefined }],
    ["mismatched provider", { agent: "claude" }],
    ["missing model", { model: undefined }],
    ["blank model", { model: { ...astra, modelId: " " } }],
  ] as const)(
    "[MODEL-080|test|retry-invalid-snapshot-keeps-queue] rejects %s before an idle snapshot can wake a sibling",
    async (_, invalid) => {
      const { source, store } = await ready()
      source.refuse("send", "not-supported", {
        code: "selection_changed",
        message: "stale",
      })
      expect(await send(store, "retry later")).toBe("refused")
      source.refuse("send", undefined)
      await turn(source, 2, true, "claude")
      store.dispatch(changeModel({ sessionId: "a", model: astra }))
      expect(await send(store, "sibling")).toBe("waiting")
      const { outbox, transcripts } = store.getState().workspace
      vi.spyOn(source, "transcript").mockResolvedValueOnce({
        ...emptyTranscript("a"),
        revision: 3,
        agent: "codex",
        model: astra,
        ...invalid,
      })
      expect(await retry(store, outbox.a[0].id)).toBe("unknown")
      await settle(20)
      expect(asked(source, "setModel")).toHaveLength(0)
      expect(asked(source, "send")).toHaveLength(1)
      expect(store.getState().workspace.transcripts.a).toBe(transcripts.a)
      expect(store.getState().workspace.outbox.a).toBe(outbox.a)
    },
  )

  it("keeps a stale refusal retryable if the requested snapshot fails", async () => {
    const { source, store } = await ready()
    source.refuse("send", "not-supported", {
      code: "selection_changed",
      message: "stale",
    })
    expect(await send(store, "retry later")).toBe("refused")
    const [failed] = store.getState().workspace.outbox.a
    source.refuse("send", undefined)
    source.refuse("transcript", "unavailable")
    expect(await retry(store, failed.id)).toBe("unknown")
    expect(store.getState().workspace.outbox.a[0]).toBe(failed)
    expect(asked(source, "send")).toHaveLength(1)
    source.refuse("transcript", undefined)
    expect(await retry(store, failed.id)).toBe("sent")
    expect(asked(source, "send")).toHaveLength(2)
  })

  it("keeps a pick when another client passes through it, and applies it on send", async () => {
    const { source, store } = await ready()
    source.setModel = vi.fn(reconciles(source))
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    for (const [model, revision] of [
      [next, 200],
      [astra, 201],
    ] as const) {
      source.emit({
        kind: "session",
        session: summary("a", "desktop", 1000, "idle", { model, revision }),
      })
      await settle()
    }
    expect(store.getState().workspace.stagedModels.a).toEqual(next)
    expect(await send(store, "on my pick")).toBe("sent")
    expect(source.setModel).toHaveBeenCalledWith(
      "a",
      { agent: "claude", modelId: next.modelId },
      expect.objectContaining({ requestId: expect.any(String) }),
      "person",
    )
    expect(asked(source, "send").at(-1)?.[1]).toMatchObject({ model: next })
  })

  it("holds a send with a staged pick while this window's access change is on its way", async () => {
    const { source, store } = await ready()
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    store.dispatch(workspaceActions.accessChanging({ sessionId: "a", mode: "auto" }))
    store.dispatch(setComposerText({ sessionId: "a", text: "waits" }))
    expect(modelChanging(store.getState().workspace, "a")).toBe(true)
    expect(await send(store, "waits")).toBe("not-asked")
    expect(store.getState().workspace.composerText.a?.text).toBe("waits")
    expect(store.getState().workspace.outbox.a ?? []).toEqual([])
    expect(asked(source, "setModel")).toHaveLength(0)
  })

  it("keeps a take-back staged while an earlier change can still land", async () => {
    const { source, store } = await ready()
    source.setModel = async (_id, _model, id) => receipt(id.requestId)
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    await send(store, "receipt only")
    expect(store.getState().workspace.modelChoices.a).toBeUndefined()
    store.dispatch(changeModel({ sessionId: "a", model: opus }))
    expect(store.getState().workspace.stagedModels.a).toEqual(opus)
    source.emit({
      kind: "transcript",
      transcript: { ...emptyTranscript("a"), revision: 3, agent: "claude", model: next },
    })
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 1000, "idle", { model: next, revision: 300 }),
    })
    await settle()
    expect(selectNextModel(store.getState(), "a")).toEqual(opus)
    source.setModel = vi.fn(reconciles(source))
    expect(await send(store, "back on opus")).toBe("sent")
    expect(source.setModel).toHaveBeenCalledWith(
      "a",
      { agent: "claude", modelId: opus.modelId },
      expect.objectContaining({ requestId: expect.any(String) }),
      "person",
    )
    expect(asked(source, "send").at(-1)?.[1]).toMatchObject({ model: opus })
  })

  it("keeps a take-back staged while the source holds another change", async () => {
    const { source, store } = await ready()
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    source.emit({
      kind: "transcript",
      transcript: {
        ...emptyTranscript("a"),
        revision: 2,
        modelControl: {
          pending: {
            requestId: "other",
            requestedModel: next.modelId,
            status: "changing",
          },
        },
      },
    })
    await settle()
    store.dispatch(changeModel({ sessionId: "a", model: opus }))
    // Another client's change lands; the take-back still decides the next send.
    source.emit({
      kind: "transcript",
      transcript: { ...emptyTranscript("a"), revision: 3 },
    })
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 1000, "idle", { model: next, revision: 400 }),
    })
    await settle()
    expect(selectNextModel(store.getState(), "a")).toEqual(opus)
    source.setModel = vi.fn(reconciles(source))
    expect(await send(store, "back on opus")).toBe("sent")
    expect(source.setModel).toHaveBeenCalledWith(
      "a",
      { agent: "claude", modelId: opus.modelId },
      expect.objectContaining({ requestId: expect.any(String) }),
      "person",
    )
  })

  it("holds a send while the source makes a model control now", async () => {
    const { source, store } = await ready()
    source.emit({
      kind: "transcript",
      transcript: {
        ...emptyTranscript("a"),
        revision: 2,
        modelControl: {
          pending: { requestId: "x", requestedModel: next.modelId, status: "changing" },
        },
      },
    })
    await settle()
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    expect(modelChanging(store.getState().workspace, "a")).toBe(true)
    expect(await send(store, "waits")).toBe("not-asked")
    expect(asked(source, "setModel")).toHaveLength(0)
    expect(asked(source, "send")).toHaveLength(0)
  })

  // Nothing settles a change the source left unconfirmed until something
  // asks, and the source settles it before it takes a message (or refuses
  // the message): holding the send waited forever.
  it("sends while the source has a model change left unconfirmed, for the source to settle first", async () => {
    const { source, store } = await ready()
    source.emit({
      kind: "transcript",
      transcript: {
        ...emptyTranscript("a"),
        revision: 2,
        modelControl: {
          pending: {
            requestId: "x",
            requestedModel: next.modelId,
            status: "recovery_required",
          },
        },
      },
    })
    await settle()
    expect(modelChanging(store.getState().workspace, "a")).toBe(false)
    expect(await send(store, "goes")).toBe("sent")
    expect(asked(source, "setModel")).toHaveLength(0)
    expect(asked(source, "send")).toHaveLength(1)
  })

  it("ignores a stale attempt and a completion for another entry", async () => {
    const { source, store } = await ready()
    source.hold("setModel")
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    const pending = send(store, "one")
    const choice = store.getState().workspace.modelChoices.a
    if (choice?.state !== "asking") throw new Error("missing ask")
    for (const change of [
      { messageId: "other" },
      { attempt: { ...choice.attempt, requestId: "other" } },
      { attempt: { ...choice.attempt, method: "switchAgent" as const } },
      { selection: { ...choice.selection, agent: "codex" } },
    ]) {
      store.dispatch(
        workspaceActions.modelChoiceSettled({
          sessionId: "a",
          choice: {
            ...choice,
            ...change,
            state: "confirmed",
          },
        }),
      )
      expect(store.getState().workspace.modelChoices.a).toEqual(choice)
    }
    await source.release("setModel")
    await pending
  })

  it("[MODEL-080|test|session-closed-forgets] forgets a removed target's pick and ignores its late receipt", async () => {
    const { source, store } = await ready()
    source.hold("setModel")
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    const pending = send(store, "before archive")
    await settle()
    await store.dispatch(archiveSession({ sessionId: "a", initiator: "person" }))
    await settle()
    expect(store.getState().workspace.modelChoices.a).toBeUndefined()
    expect(store.getState().workspace.stagedModels.a).toBeUndefined()
    await source.release("setModel")
    await pending
    expect(store.getState().workspace.modelChoices.a).toBeUndefined()
  })

  it("keeps original review answers and Stop independent of a staged pick", async () => {
    const { source, store } = await ready()
    const approval = {
      id: "original",
      command: "cargo test",
      reason: "Tests",
      origin: { kind: "agent" as const },
      ask: "tool" as const,
      options: [{ id: "allow", label: "Allow", choice: "once" as const }],
    }
    source.emit({
      kind: "transcript",
      transcript: {
        ...emptyTranscript("a"),
        revision: 2,
        approvals: [approval],
        activity: { label: "Working", since: 1 },
      },
    })
    await settle()
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(store.getState().workspace.transcripts.a?.approvals).toEqual([approval])
    await store.dispatch(
      approve({
        sessionId: "a",
        approvalId: "original",
        scope: "once",
        initiator: "person",
        optionId: "allow",
      }),
    )
    await store.dispatch(stopTurn({ sessionId: "a", initiator: "person" }))
    expect(asked(source, "approve")).toHaveLength(1)
    expect(asked(source, "stop")).toHaveLength(1)
    expect(asked(source, "setModel")).toHaveLength(0)
  })

  it("stops a turn in a session held off screen, and in no other off screen", async () => {
    const { source, store } = await ready()
    for (const sessionId of ["a", "c"])
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript(sessionId),
          revision: 2,
          activity: { label: "Working", since: 1 },
        },
      })
    await settle()
    // "a" is held by a call; "c" is not; neither is in a pane.
    store.dispatch(workspaceActions.sessionHeld({ sessionId: "a" }))
    store.dispatch(newSession())
    await settle()
    expect(store.getState().workspace.transcripts.a).toBeDefined()
    expect(await store.dispatch(stopTurn({ sessionId: "c", initiator: "person" }))).toBe(
      "not-asked",
    )
    // Asked of the source (this fake refuses a stop, which is its answer to give).
    expect(
      await store.dispatch(stopTurn({ sessionId: "a", initiator: "person" })),
    ).not.toBe("not-asked")
    expect(asked(source, "stop").map((call) => call[1])).toEqual(["a"])
    // The source is told which session to keep following, and when to stop.
    store.dispatch(workspaceActions.sessionHeld({ sessionId: null }))
    expect(asked(source, "keepFollowing").map((call) => call[1])).toEqual(["a", null])
  })

  it("follows a held new chat only once the source knows it", async () => {
    const { source, store } = await ready()
    const draft = store.dispatch(newSession())!
    // A call on a new chat's home holds it before its first message.
    store.dispatch(workspaceActions.sessionHeld({ sessionId: draft }))
    await settle()
    expect(asked(source, "keepFollowing")).toEqual([])
    // Its first message is on its way: the source still holds no such chat.
    void send(store, "start it", draft)
    await settle()
    expect(asked(source, "keepFollowing")).toEqual([])
    source.emit({
      kind: "session",
      session: summary(draft, "start it", 2000, "running", { revision: 1 }),
    })
    await settle()
    expect(asked(source, "keepFollowing").map((call) => call[1])).toEqual([draft])
  })

  it("releases the request after the fresh view and sends again without a mutation", async () => {
    const { source, store } = await ready()
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "first")).toBe("sent")
    expect(selectNextModel(store.getState(), "a")).toEqual(next)
    expect(store.getState().workspace.modelChoices.a).toBeUndefined()
    expect(modelUnsettled(store.getState().workspace, "a")).toBe(false)
    // The chat runs the pick now: the next send makes it without asking again.
    const asks = asked(source, "setModel").length
    expect(await send(store, "confirmed")).toBe("sent")
    expect(asked(source, "setModel")).toHaveLength(asks)
    expect(store.getState().workspace.stagedModels.a).toBeUndefined()
  })
})

it("[MODEL-080|test|send-while-turn-runs-waits] asks on idle and sends waiting messages in order without steering", async () => {
  const { source, store } = await ready()
  await turn(source, 2, true)
  store.dispatch(changeModel({ sessionId: "a", model: astra }))
  expect(await send(store, "first")).toBe("waiting")
  expect(await send(store, "second")).toBe("waiting")
  expect(store.getState().workspace.outbox.a.map((row) => row.selection)).toEqual(
    Array(2).fill({ agent: "codex", modelId: astra.modelId }),
  )
  expect(asked(source, "setModel")).toHaveLength(0)
  expect(asked(source, "send")).toHaveLength(0)
  await turn(source, 3, false)
  await settle()
  expect(asked(source, "setModel")).toHaveLength(1)
  expect(asked(source, "send").map((call) => call[1])).toMatchObject([
    { text: "first", queued: true },
    { text: "second", queued: true },
  ])
})

it.each([false, true])(
  "[MODEL-080|test|queued-pickless-inherits-selection] a follower inherits failure without asking again, uncertain %s",
  async (uncertain) => {
    const { source, store } = await ready()
    await turn(source, 2, true)
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    await send(store, "first")
    await send(store, "second")
    source.setModel = vi
      .fn()
      .mockRejectedValueOnce(
        new WorkspaceModelError("unavailable", uncertain, {
          code: "unavailable",
          message: "unavailable",
        }),
      )
      .mockImplementation(reconciles(source))
    await turn(source, 3, false)
    expect(source.setModel).toHaveBeenCalledTimes(1)
    expect(asked(source, "send")).toHaveLength(0)
    expect(store.getState().workspace.outbox.a.map((row) => row.delivery)).toMatchObject(
      Array(2).fill({ state: "failed", diagnostic: { code: "unavailable" } }),
    )
    const [first, follower] = store.getState().workspace.outbox.a
    expect(follower.attempt).toBeUndefined()
    expect(await retry(store, follower.id)).toBe("sent")
    const calls = vi.mocked(source.setModel).mock.calls
    expect(calls).toHaveLength(2)
    if (uncertain) expect(calls[1][2]).toEqual(first.attempt)
    else expect(calls[1][2].requestId).not.toBe(calls[0][2].requestId)
    expect(asked(source, "send").map((call) => call[1])).toMatchObject([
      { messageId: follower.id, text: "second", selection: follower.selection },
    ])
  },
)

it("[MODEL-080|test|repick-while-waiting] ends failure propagation at a second deliberate pick of the same model", async () => {
  const { source, store } = await ready()
  await turn(source, 2, true)
  store.dispatch(changeModel({ sessionId: "a", model: astra }))
  await send(store, "first")
  await send(store, "inherited")
  store.dispatch(changeModel({ sessionId: "a", model: astra }))
  await send(store, "picked again")
  source.setModel = vi
    .fn()
    .mockRejectedValueOnce(new WorkspaceModelError("not-supported", false))
    .mockImplementation(reconciles(source))
  await turn(source, 3, false)
  await settle(30)
  const calls = vi.mocked(source.setModel).mock.calls
  expect(calls).toHaveLength(2)
  expect(calls[1][2].requestId).not.toBe(calls[0][2].requestId)
  expect(asked(source, "send").map((call) => call[1])).toMatchObject([
    { text: "picked again", selection: { agent: "codex", modelId: astra.modelId } },
  ])
})

it("[MODEL-080|test|turn-running-waits-s6-refuses] retains the attempt until a journaled refusal", async () => {
  const { source, store } = await ready()
  source.refuse("setModel", "unavailable", { code: "turn_running", message: "busy" })
  store.dispatch(changeModel({ sessionId: "a", model: next }))
  expect(await send(store, "busy")).toBe("waiting")
  const [waiting] = store.getState().workspace.outbox.a
  expect(waiting.attempt).toBeDefined()
  await turn(source, 2, true)
  expect(asked(source, "setModel")).toHaveLength(1)
  source.refuse("setModel", "not-supported", {
    code: "model_change_not_applied",
    message: "refused",
  })
  await turn(source, 3, false)
  expect(asked(source, "setModel").map((call) => call[3])).toEqual([
    waiting.attempt,
    waiting.attempt,
  ])
  const [failed] = store.getState().workspace.outbox.a
  expect(failed.delivery?.state).toBe("failed")
  expect(failed.attempt).toBeUndefined()
  source.refuse("setModel", undefined)
  expect(await retry(store, waiting.id)).toBe("sent")
  expect(asked(source, "setModel")[2][3]).not.toEqual(waiting.attempt)
})

it("[MODEL-080|test|retry-unknown-reuses-attempt] replays the same request even if the runtime now matches", async () => {
  const { source, store } = await ready()
  source.setModel = vi
    .fn()
    .mockRejectedValueOnce(
      new WorkspaceModelError("unavailable", true, {
        code: "model_change_uncertain",
        message: "unknown",
      }),
    )
    .mockImplementation(reconciles(source))
  store.dispatch(changeModel({ sessionId: "a", model: astra }))
  expect(await send(store, "unknown")).toBe("unknown")
  const [failed] = store.getState().workspace.outbox.a
  await turn(source, 2, false, "codex")
  expect(await retry(store, failed.id)).toBe("sent")
  const calls = vi.mocked(source.setModel).mock.calls
  expect(calls[1]).toEqual(calls[0])
  expect(calls[1][2]).toMatchObject({
    method: "switchAgent",
    requestId: expect.any(String),
  })
})

it("retires a lost attempt on both entries when a later send gets its terminal refusal", async () => {
  const { source, store } = await ready()
  source.setModel = vi
    .fn()
    .mockRejectedValueOnce(new WorkspaceModelError("unavailable", true))
    .mockRejectedValueOnce(new WorkspaceModelError("not-supported", false))
    .mockImplementation(reconciles(source))
  store.dispatch(changeModel({ sessionId: "a", model: next }))
  expect(await send(store, "lost")).toBe("unknown")
  const [first] = store.getState().workspace.outbox.a
  expect(first.attempt).toBeDefined()
  expect(await send(store, "same pick")).toBe("refused")
  expect(store.getState().workspace.outbox.a.map((row) => row.attempt)).toEqual([
    undefined,
    undefined,
  ])
  expect(await retry(store, first.id)).toBe("sent")
  const calls = vi.mocked(source.setModel).mock.calls
  expect(calls[1][2]).toEqual(first.attempt)
  expect(calls[2][2].requestId).not.toEqual(first.attempt?.requestId)
})

it.each(["model_change_not_applied", "selection_changed"])(
  "[MODEL-080|test|retry-refused-mints-attempt] chooses a new method after %s",
  async (code) => {
    const { source, store } = await ready()
    source.refuse("setModel", "not-supported", { code, message: "refused" })
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "retry")).toBe("refused")
    const [failed] = store.getState().workspace.outbox.a
    await turn(source, 2, false, "codex")
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 1000, "idle", { model: astra, revision: 3 }),
    })
    source.refuse("setModel", undefined)
    expect(await retry(store, failed.id)).toBe("sent")
    const attempts = asked(source, "setModel").map((call) => call[3] as ModelAttempt)
    expect(attempts.map((a) => a.method)).toEqual(["setModel", "switchAgent"])
    expect(attempts[1].requestId).not.toBe(attempts[0].requestId)
  },
)

it("[MODEL-080|test|waiting-entry-removed] preserves the pick when unasked and the attempt after an unsettled ask", async () => {
  const { source, store } = await ready()
  await turn(source, 2, true)
  store.dispatch(changeModel({ sessionId: "a", model: next }))
  await send(store, "unasked")
  const discard = () =>
    store.dispatch(
      discardUnsent({
        sessionId: "a",
        messageId: store.getState().workspace.outbox.a[0].id,
      }),
    )
  discard()
  expect(store.getState().workspace.stagedModels.a).toEqual(next)
  await turn(source, 3, false)
  expect(asked(source, "setModel")).toHaveLength(0)
  source.refuse("setModel", "unavailable", { code: "turn_running", message: "busy" })
  expect(await send(store, "asked")).toBe("waiting")
  discard()
  expect(store.getState().workspace.modelChoices.a?.state).toBe("unknown")
  source.refuse("setModel", undefined)
  expect(await send(store, "again")).toBe("sent")
  const calls = asked(source, "setModel")
  expect(calls[1]).toEqual(calls[0])
})

it.each(["row", "session", "attempt", "same pick", "different pick"])(
  "[MODEL-080|test|late-answer-dropped] holds the exact attempt and preserves a replacement %s during refresh",
  async (replacement) => {
    const { source, store } = await ready()
    source.hold("transcript")
    const before = asked(source, "transcript").length
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    const pending = send(store, "original")
    await settle()
    expect(asked(source, "transcript")).toHaveLength(before + 1)
    const active = store.getState().workspace.modelChoices.a
    if (active?.state !== "asking") throw new Error("missing model request")
    const [message] = store.getState().workspace.outbox.a
    expect(modelChanging(store.getState().workspace, "a")).toBe(true)
    expect(await send(store, "blocked")).toBe("not-asked")
    const replaced = {
      ...active,
      attempt: { ...active.attempt, method: "switchAgent" as const },
    }
    switch (replacement) {
      case "session":
        store.dispatch(
          workspaceActions.sessionRemoved({
            sessionId: "a",
            revision: 3,
            draftId: "replacement",
          }),
        )
        source.emit({
          kind: "session",
          session: summary("a", "desktop", 1001, "idle", { model: astra, revision: 4 }),
        })
        break
      case "row":
        store.dispatch(
          workspaceActions.transcriptLoaded({
            transcript: {
              ...emptyTranscript("a"),
              revision: 7,
              messages: [{ ...message, delivery: undefined }],
            },
          }),
        )
        break
      case "attempt":
        store.dispatch(
          workspaceActions.modelChoiceAsked({ sessionId: "a", choice: replaced }),
        )
        break
      default:
        store.dispatch(
          changeModel({
            sessionId: "a",
            model: replacement === "same pick" ? next : astra,
          }),
        )
    }
    const staged = store.getState().workspace.stagedModels.a
    await source.release("transcript")
    const keepsRow = replacement === "same pick" || replacement === "different pick"
    expect(await pending).toBe(keepsRow ? "sent" : "not-asked")
    expect(asked(source, "send")).toHaveLength(keepsRow ? 1 : 0)
    expect(store.getState().workspace.stagedModels.a).toBe(staged)
    expect(store.getState().workspace.modelChoices.a).toEqual(
      replacement === "attempt" ? replaced : undefined,
    )
    if (replacement === "attempt") {
      expect(store.getState().workspace.outbox.a[0]).toMatchObject({
        attempt: replaced.attempt,
        delivery: { state: "sending" },
      })
    }
  },
)

it("retries the read before a later send and keeps the original row guarded after another window moved", async () => {
  const { source, store } = await ready()
  source.refuse("transcript", "unavailable")
  store.dispatch(changeModel({ sessionId: "a", model: astra }))
  expect(await send(store, "original")).toBe("unknown")
  const [failed] = store.getState().workspace.outbox.a
  expect(await retry(store, failed.id)).toBe("unknown")
  expect(await send(store, "blocked")).toBe("not-asked")
  expect(asked(source, "send")).toHaveLength(0)
  expect(store.getState().workspace.outbox.a).toEqual([failed])
  source.refuse("transcript", undefined)
  source.emit({
    kind: "session",
    session: summary("a", "desktop", 1001, "idle", { model: next, revision: 3 }),
  })
  expect(await send(store, "follow")).toBe("sent")
  expect(await retry(store, failed.id)).toBe("sent")
  expect(asked(source, "setModel")).toHaveLength(1)
  expect(asked(source, "send").map((call) => call[1])).toMatchObject([
    { text: "follow", selection: { agent: "claude", modelId: next.modelId } },
    { text: "original", selection: { agent: "codex", modelId: astra.modelId } },
  ])
})

it.each(["retry", "discard"])(
  "a queued applied choice waits for a fresh view after %s",
  async (action) => {
    const { source, store } = await ready()
    await turn(source, 2, true)
    source.refuse("transcript", "unavailable")
    store.dispatch(changeModel({ sessionId: "a", model: astra }))
    expect(await send(store, "first")).toBe("waiting")
    store.dispatch(changeModel({ sessionId: "a", model: next }))
    expect(await send(store, "second")).toBe("waiting")
    await turn(source, 3, false)
    await settle()
    const [failed, waiting] = store.getState().workspace.outbox.a
    expect(failed.delivery).toMatchObject({ state: "failed", selectionApplied: true })
    expect(waiting.delivery?.state).toBe("waiting")
    expect(asked(source, "setModel")).toHaveLength(1)
    expect(asked(source, "send")).toHaveLength(0)
    source.refuse("transcript", undefined)
    if (action === "retry") expect(await retry(store, failed.id)).toBe("sent")
    else store.dispatch(discardUnsent({ sessionId: "a", messageId: failed.id }))
    await settle(30)
    expect(asked(source, "setModel").map((call) => call[3])).toMatchObject([
      { method: "switchAgent" },
      { method: "switchAgent" },
    ])
    expect(asked(source, "send").map((call) => call[1])).toMatchObject(
      action === "retry" ? [{ text: "first" }, { text: "second" }] : [{ text: "second" }],
    )
  },
)

it("does not consume a newer pick during a send that must refresh first", async () => {
  const { source, store } = await ready()
  source.refuse("transcript", "unavailable")
  store.dispatch(changeModel({ sessionId: "a", model: astra }))
  expect(await send(store, "original")).toBe("unknown")
  source.refuse("transcript", undefined)
  source.hold("transcript")
  const pending = send(store, "follow")
  store.dispatch(changeModel({ sessionId: "a", model: next }))
  await source.release("transcript")
  expect(await pending).toBe("not-asked")
  expect(store.getState().workspace.stagedModels.a).toEqual(next)
  expect(asked(source, "send")).toHaveLength(0)
  expect(asked(source, "setModel")).toHaveLength(1)
})
