import { describe, expect, it } from "vitest"
import {
  initialProfiles,
  modelsFor,
  pickable,
  newDraft,
  profilesReducer,
  runnable,
  type TeamModel,
  withAgent,
  type ProfilesEvent,
  type ProfilesState,
  type TeamProfile,
} from "./team-profiles"
import { agentForProvider } from "../../model/composer-options"
import { listedModels } from "../../../test/listed-models"

const keyModels = (): readonly TeamModel[] =>
  listedModels().map(({ provider, modelId, displayName }) => ({
    agent: agentForProvider(provider) ?? "",
    modelId,
    displayName,
  }))

const kept: TeamProfile = {
  id: "pf_one",
  name: "Reviewer",
  agent: "claude",
  model: "claude-opus-5",
  access: "auto",
  bound: 2,
}

const run = (...events: ProfilesEvent[]): ProfilesState =>
  events.reduce(profilesReducer, initialProfiles)

describe("team profiles section", () => {
  it("starts a new profile on Claude with one of its models", () => {
    const draft = newDraft(listedModels())
    expect(draft.agent).toBe("claude")
    expect(modelsFor("claude", listedModels()).map((model) => model.modelId)).toContain(
      draft.model,
    )
  })

  it("picks one of the new agent's models when the agent changes", () => {
    const draft = withAgent(newDraft(listedModels()), "codex", listedModels())
    expect(modelsFor("codex", listedModels()).map((model) => model.modelId)).toContain(
      draft.model,
    )
    expect(withAgent(draft, "codex", listedModels())).toBe(draft)
  })

  it("does not save a draft with no name", () => {
    expect(run({ type: "add", models: listedModels() }, { type: "save" }).kind).toBe(
      "editing",
    )
  })

  it("sends the trimmed draft once and settles only for its own send", () => {
    const editing = run({ type: "add", models: listedModels() })
    if (editing.kind !== "editing") throw new Error("not editing")
    const sending = run(
      { type: "add", models: listedModels() },
      { type: "draft", draft: { ...editing.draft, name: "  Reviewer " } },
      { type: "save" },
    )
    expect(sending).toMatchObject({
      kind: "sending",
      change: { kind: "save", draft: { name: "Reviewer" } },
    })
    expect(profilesReducer(sending, { type: "settled", seq: sending.seq - 1 })).toBe(
      sending,
    )
    expect(profilesReducer(sending, { type: "settled", seq: sending.seq }).kind).toBe(
      "idle",
    )
  })

  it("asks for another model when the team's key no longer lists the profile's", () => {
    const left = keyModels().filter((model) => model.modelId !== kept.model)
    expect(runnable(kept, keyModels())).toBe(true)
    expect(runnable(kept, left)).toBe(false)
    const editing = run({ type: "edit", profile: kept, models: left })
    expect(editing).toMatchObject({ kind: "editing", draft: { id: "pf_one", model: "" } })
    expect(profilesReducer(editing, { type: "save" }).kind).toBe("editing")
  })

  it("offers in the menu each model whose agent this window knows", () => {
    expect(pickable(keyModels()).map((model) => model.modelId)).toEqual(
      listedModels().map((model) => model.modelId),
    )
    expect(pickable([{ agent: "unheard-of", modelId: "m", displayName: "M" }])).toEqual(
      [],
    )
  })

  it("keeps the sheet open with the draft when a save is refused", () => {
    const sending = run(
      { type: "edit", profile: kept, models: keyModels() },
      { type: "save" },
    )
    const refused = profilesReducer(sending, {
      type: "refused",
      seq: sending.seq,
      code: "profile_model_unknown",
    })
    expect(refused).toMatchObject({
      kind: "editing",
      draft: { id: "pf_one", name: "Reviewer", access: "auto" },
      refusal: { code: "profile_model_unknown", change: "save" },
    })
  })

  it("says why a remove was refused and takes no second change while one is on its way", () => {
    const sending = run({ type: "remove", id: "pf_one" })
    expect(profilesReducer(sending, { type: "add", models: listedModels() })).toBe(
      sending,
    )
    expect(profilesReducer(sending, { type: "remove", id: "pf_two" })).toBe(sending)
    expect(
      profilesReducer(sending, {
        type: "refused",
        seq: sending.seq,
        code: "profile_in_use",
      }),
    ).toMatchObject({
      kind: "idle",
      refusal: { code: "profile_in_use", change: "remove" },
    })
  })
})
