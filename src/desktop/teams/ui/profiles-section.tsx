import { useEffect, useReducer, useRef } from "react"
import { teamRefusal } from "@nessa/client/internal"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { ComposerAccessMode } from "@nessa-ui/react/composer-access-mode"
import { accessFor, shieldFor } from "../../ui/access-shield"
import { AgentMark } from "../../../onboarding/ui/agent-mark"
import { useDescribedAgents } from "../../../onboarding/ui/use-described-agents"
import { CatalogueModelPicker } from "../../ui/catalogue-model-picker"
import { shortModelName, type ComposerModel } from "../../model/composer-options"
import { DesktopIcon } from "../../ui/icons"
import { IconButton } from "../../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { agentName } from "../../workspace/model/workspace-index"
import {
  draftReady,
  initialProfiles,
  modelsFor,
  pickable,
  profileAgents,
  profilesReducer,
  runnable,
  modelRefOf,
  withModel,
  type ProfileAgent,
  type ProfileChange,
  type ProfileDraft,
  type TeamModel,
  type TeamProfile,
  type TeamProfiles,
} from "../model/team-profiles"
import type { Shown } from "../model/team-reads"
import { ReadFailure } from "./read-failure"
import { profileRefusalText } from "./refusal-text"
import "./teams.css"

const noModels: readonly TeamModel[] = []

function modelWord(
  agent: ProfileAgent,
  model: string,
  models: readonly ComposerModel[],
): string {
  const known = modelsFor(agent, models).find((each) => each.modelId === model)
  return known ? shortModelName(known, models) : model
}

function ProfileActions({
  profile,
  disabled,
  onEdit,
  onRemove,
}: {
  profile: TeamProfile
  disabled: boolean
  onEdit: () => void
  onRemove: () => void
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="plain"
          size="icon-sm"
          className="teams-person-actions"
          aria-label={`Actions for ${profile.name}`}
          disabled={disabled}
        >
          <DesktopIcon name="moreHorizontal" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <MenuItem data-close-immediately onSelect={onEdit}>
          Edit
        </MenuItem>
        <MenuItem data-close-immediately onSelect={onRemove}>
          Remove
        </MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function ProfilesSection({
  profiles,
  catalogue,
  onChange,
}: {
  profiles: Shown<TeamProfiles>
  catalogue: readonly ComposerModel[]
  onChange: (change: ProfileChange) => Promise<void>
}) {
  useDescribedAgents()
  const [state, dispatch] = useReducer(profilesReducer, initialProfiles)
  const sent = useRef(0)

  useEffect(() => {
    if (state.kind !== "sending" || sent.current === state.seq) return
    sent.current = state.seq
    const seq = state.seq
    onChange(state.change).then(
      () => dispatch({ type: "settled", seq }),
      (error: unknown) => dispatch({ type: "refused", seq, code: teamRefusal(error) }),
    )
  }, [state, onChange])

  const listed = profiles.kind === "read" ? profiles.value.profiles : undefined
  const offered = profiles.kind === "read" ? profiles.value.models : noModels
  const models = pickable(offered)
  const sending = state.kind === "sending"
  const editing =
    state.kind === "editing"
      ? state
      : state.kind === "sending" && state.change.kind === "save"
        ? { draft: state.change.draft, refusal: undefined }
        : undefined

  return (
    <div className="teams-section" data-team-profiles="">
      <div className="teams-section-head">
        <h3>Profiles</h3>
        <IconButton
          icon="add"
          label="Add profile"
          size="sm"
          tone="muted"
          disabled={sending || profiles.kind !== "read"}
          onClick={() => dispatch({ type: "add", models })}
        />
      </div>
      <p className="teams-refusal" role="status">
        {state.kind === "idle" && state.refusal
          ? profileRefusalText(state.refusal)
          : null}
      </p>
      <div className="teams-card">
        {profiles.kind === "failed" ? (
          <ReadFailure text="Profiles couldn’t be read." retry={profiles.retry} />
        ) : null}
        {listed && listed.length === 0 ? (
          <p className="teams-empty">Nothing yet</p>
        ) : null}
        {listed?.map((profile) => (
          <div key={profile.id} className="teams-item" data-profile-row={profile.id}>
            <span className="teams-profile-mark">
              <AgentMark id={profile.agent} name={agentName(profile.agent)} />
            </span>
            <span className="teams-row-text">
              <span className="teams-row-name">{profile.name}</span>
            </span>
            <span className="teams-row-side">
              <span data-model-missing={runnable(profile, offered) ? undefined : ""}>
                {runnable(profile, offered)
                  ? modelWord(profile.agent, profile.model, models)
                  : `${modelWord(profile.agent, profile.model, catalogue)} isn’t available`}
              </span>
              <ProfileActions
                profile={profile}
                disabled={state.kind !== "idle"}
                onEdit={() => dispatch({ type: "edit", profile, models: offered })}
                onRemove={() => dispatch({ type: "remove", id: profile.id })}
              />
            </span>
          </div>
        ))}
      </div>
      {editing ? (
        <ProfileSheet
          draft={editing.draft}
          models={models}
          refusal={editing.refusal ? profileRefusalText(editing.refusal) : undefined}
          sending={sending}
          onDraft={(draft) => dispatch({ type: "draft", draft })}
          onSave={() => dispatch({ type: "save" })}
          onCancel={() => dispatch({ type: "cancel" })}
        />
      ) : null}
    </div>
  )
}

function ProfileSheet({
  draft,
  models,
  refusal,
  sending,
  onDraft,
  onSave,
  onCancel,
}: {
  draft: ProfileDraft
  models: readonly ComposerModel[]
  refusal: string | undefined
  sending: boolean
  onDraft: (draft: ProfileDraft) => void
  onSave: () => void
  onCancel: () => void
}) {
  return (
    <Dialog
      open
      size="md"
      title={draft.id ? "Edit profile" : "New profile"}
      className="teams-dialog teams-profile-sheet"
      onOpenChange={(open) => {
        if (!open && !sending) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" disabled={sending} onClick={onCancel}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={sending || !draftReady(draft)}
            onClick={onSave}
          >
            Save
          </Button>
        </>
      }
    >
      <form
        className="teams-profile-form"
        onSubmit={(event) => {
          event.preventDefault()
          onSave()
        }}
      >
        <Input
          className="teams-profile-name"
          type="text"
          aria-label="Profile name"
          placeholder="Name"
          autoFocus
          maxLength={80}
          disabled={sending}
          value={draft.name}
          onChange={(event) => onDraft({ ...draft, name: event.target.value })}
        />
        <div className="teams-profile-fields">
          <span className="teams-profile-label" id="teams-profile-model-label">
            Model
          </span>
          <span
            className="teams-profile-field"
            role="group"
            aria-labelledby="teams-profile-model-label"
          >
            <CatalogueModelPicker
              models={models}
              value={modelRefOf(draft, models)}
              agents={profileAgents()}
              disabled={sending}
              onChange={(model) => onDraft(withModel(draft, model))}
              className="teams-profile-model"
            />
          </span>
          <span className="teams-profile-label" aria-hidden="true">
            Access
          </span>
          <span className="teams-profile-field">
            <ComposerAccessMode
              showLabel
              value={shieldFor(draft.access)}
              disabled={sending}
              onValueChange={(mode) => onDraft({ ...draft, access: accessFor(mode) })}
              className="desktop-chip teams-profile-access"
              contentClassName="desktop-popover"
              title=""
            />
          </span>
        </div>
        {refusal ? (
          <p className="teams-refusal" role="status">
            {refusal}
          </p>
        ) : null}
        <button type="submit" hidden />
      </form>
    </Dialog>
  )
}
