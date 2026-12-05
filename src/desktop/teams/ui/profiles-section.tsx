import { useEffect, useReducer, useRef } from "react"
import { teamRefusal } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { AgentMark } from "../../../onboarding/ui/agent-mark"
import { findComposerModel } from "../../ui/catalogue-model-picker"
import { shortModelName } from "../../model/composer-options"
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
  profileAccesses,
  profileAgents,
  profilesReducer,
  withAgent,
  type ProfileAccess,
  type ProfileAgent,
  type ProfileChange,
  type ProfileDraft,
  type TeamProfile,
  type TeamProfiles,
} from "../model/team-profiles"
import type { Shown } from "../model/team-reads"
import { profileRefusalText } from "./refusal-text"
import "./teams.css"

const accessWords: Record<ProfileAccess, string> = {
  ask: "Ask",
  auto: "Auto",
  full: "Full",
}

function modelWord(agent: ProfileAgent, model: string): string {
  const listed = modelsFor(agent).find((each) => each.modelId === model)
  const known = listed && findComposerModel(listed.provider, listed.modelId)
  return known ? shortModelName(known) : model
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
  onChange,
}: {
  profiles: Shown<TeamProfiles>
  onChange: (change: ProfileChange) => Promise<void>
}) {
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
          disabled={sending}
          onClick={() => dispatch({ type: "add" })}
        />
      </div>
      <p className="teams-refusal" role="status">
        {state.kind === "idle" && state.refusal
          ? profileRefusalText(state.refusal)
          : null}
      </p>
      <div className="teams-card">
        {profiles.kind === "failed" ? (
          <p className="teams-empty" role="status">
            Profiles couldn’t be read.{" "}
            <button type="button" className="teams-text-button" onClick={profiles.retry}>
              Try again
            </button>
          </p>
        ) : null}
        {listed && listed.length === 0 ? <p className="teams-empty">None yet</p> : null}
        {listed?.map((profile) => (
          <div key={profile.id} className="teams-item" data-profile-row={profile.id}>
            <span className="teams-profile-mark">
              <AgentMark id={profile.agent} name={agentName(profile.agent)} />
            </span>
            <span className="teams-row-text">
              <span className="teams-row-name">{profile.name}</span>
            </span>
            <span className="teams-row-side">
              <span>{modelWord(profile.agent, profile.model)}</span>
              <ProfileActions
                profile={profile}
                disabled={state.kind !== "idle"}
                onEdit={() => dispatch({ type: "edit", profile })}
                onRemove={() => dispatch({ type: "remove", id: profile.id })}
              />
            </span>
          </div>
        ))}
      </div>
      {editing ? (
        <ProfileSheet
          draft={editing.draft}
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
  refusal,
  sending,
  onDraft,
  onSave,
  onCancel,
}: {
  draft: ProfileDraft
  refusal: string | undefined
  sending: boolean
  onDraft: (draft: ProfileDraft) => void
  onSave: () => void
  onCancel: () => void
}) {
  const models = modelsFor(draft.agent)
  return (
    <Dialog
      open
      size="sm"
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
        <SegmentedControl
          aria-label="Agent"
          className="teams-profile-choice"
          value={draft.agent}
          onValueChange={(value) => onDraft(withAgent(draft, value as ProfileAgent))}
        >
          {profileAgents.map((agent) => (
            <SegmentedControlOption key={agent} value={agent} disabled={sending}>
              {agentName(agent)}
            </SegmentedControlOption>
          ))}
        </SegmentedControl>
        <label className="teams-profile-model">
          <select
            aria-label="Model"
            value={draft.model}
            disabled={sending}
            onChange={(event) => onDraft({ ...draft, model: event.target.value })}
          >
            {models.some((each) => each.modelId === draft.model) ? null : (
              <option value={draft.model}>{draft.model}</option>
            )}
            {models.map((model) => (
              <option key={model.modelId} value={model.modelId}>
                {model.displayName}
              </option>
            ))}
          </select>
          <DesktopIcon name="chevronDown" className="teams-profile-caret" />
        </label>
        <SegmentedControl
          aria-label="Access"
          className="teams-profile-choice"
          value={draft.access}
          onValueChange={(value) => onDraft({ ...draft, access: value as ProfileAccess })}
        >
          {profileAccesses.map((access) => (
            <SegmentedControlOption key={access} value={access} disabled={sending}>
              {accessWords[access]}
            </SegmentedControlOption>
          ))}
        </SegmentedControl>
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
