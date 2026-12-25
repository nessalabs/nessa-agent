import { useId, useReducer, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { ReplyStyleControl } from "../../../settings/ui/reply-style-control"
import { useReplyStyleGateway } from "../../../settings/ui/settings-wiring"
import { Choice, ItemRow, RowAction } from "../../../settings/ui/settings-controls"
import { channelFailure } from "../../application/ports"
import { gatewayChannelId } from "../../adapters/gateway/gateway-views"
import {
  cancelPlace,
  confirmPlace,
  pickPlace,
  placeOf,
  retryPlace,
  setChannelCoordinator,
  setChannelDefaults,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel, selectGateway } from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import { gatewayModels } from "../../application/workspace-state"
import {
  defaultsReducer,
  idleDefaults,
  shownModel,
  type DefaultsFailure,
} from "../../model/project-defaults"
import type { ModelRef } from "../../model/workspace-index"
import { CatalogueModelPicker } from "../../../ui/catalogue-model-picker"
import {
  settledPlace,
  shownPlace,
  type Place,
  type PlaceFailure,
  type WorkingElsewhere,
} from "../../model/project-place"
import { useIssues } from "../../../issues"
import { IssueSourceSetting } from "../../../issues/ui/issue-source"
import { useFeature } from "../../../app-mode"
import { ProjectAccessPage } from "./project-access-page"
import "../../../settings/ui/settings.css"
import "../../../ui/choice-menu.css"
import "./channel-settings.css"

const defaultsFailureText: Record<DefaultsFailure, string> = {
  invalid: "That model can’t start chats here. Pick another.",
  not_allowed: "You can’t change this project.",
  unavailable: "Couldn’t save that. Try again in a moment.",
}

export function ChannelModelControl({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const channel = useWorkspaceSelector((state) => selectChannel(state, channelId))
  const models = useWorkspaceSelector((state) =>
    gatewayModels(state.workspace, channel?.gatewayId ?? LOCAL_GATEWAY_ID),
  )
  const [state, step] = useReducer(defaultsReducer, idleDefaults)
  if (!channel?.defaults || gatewayChannelId(channelId) === undefined) return null
  const pick = (model: ModelRef) => {
    const seq = state.seq + 1
    step({ type: "pick", model })
    void dispatch(setChannelDefaults({ channelId, model }))
      .then((changed) =>
        step(
          changed
            ? { type: "saved", seq }
            : { type: "refused", seq, failure: "not_allowed" },
        ),
      )
      .catch((error: unknown) => {
        const failure = channelFailure(error)
        step({
          type: "refused",
          seq,
          failure:
            failure === "invalid" || failure === "not_allowed" ? failure : "unavailable",
        })
      })
  }
  return (
    <div
      role="group"
      aria-label="Model"
      aria-busy={state.kind === "saving" || undefined}
      data-channel-model={channelId}
    >
      <ItemRow
        label="Model"
        detail="New chats start on it. Chats you already have keep theirs."
        control={
          <CatalogueModelPicker
            models={models}
            value={shownModel(state, channel.defaults.model)}
            onChange={pick}
            className="choice-menu-model"
          />
        }
      />
      {state.kind === "failed" ? (
        <p role="alert" className="channel-settings-failure">
          {defaultsFailureText[state.failure]}
        </p>
      ) : null}
    </div>
  )
}

export function ChannelCoordinatorControl({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const channel = useWorkspaceSelector((state) => selectChannel(state, channelId))
  const [saving, setSaving] = useState(false)
  const [failed, setFailed] = useState<string | null>(null)
  if (!channel || channel.coordinatorOn === undefined) return null
  const on = channel.coordinatorOn
  const change = (next: "on" | "off") => {
    if (saving || (next === "on") === on) return
    setSaving(true)
    setFailed(null)
    void dispatch(setChannelCoordinator({ channelId, on: next === "on" }))
      .then((changed) => {
        if (!changed) setFailed("This window cannot change this project.")
      })
      .catch((error: unknown) => {
        setFailed(
          channelFailure(error) === "not_allowed"
            ? "You can’t change this project."
            : "Couldn’t save that. Try again in a moment.",
        )
      })
      .finally(() => setSaving(false))
  }
  return (
    <div
      role="group"
      aria-label="Coordinator"
      aria-busy={saving || undefined}
      data-channel-coordinator={channelId}
      data-coordinator-on={on ? "true" : "false"}
    >
      <ItemRow
        label="Coordinator"
        detail={
          on
            ? "Starts threads and keeps you up to date"
            : "Off. Its chat and threads stay."
        }
        unavailable={saving}
        control={
          <Choice
            label="Coordinator"
            value={on ? "on" : "off"}
            options={[
              { id: "on", label: "On" },
              { id: "off", label: "Off" },
            ]}
            onChange={change}
          />
        }
      />
      {failed ? (
        <p role="alert" className="channel-settings-failure">
          {failed}
        </p>
      ) : null}
    </div>
  )
}

export type ChannelSettingsPage = "general" | "where" | "talk" | "access"
const pageNames: Record<ChannelSettingsPage, string> = {
  general: "General",
  where: "Where it runs",
  talk: "How agents talk",
  access: "Access",
}

export default function ChannelSettingsSheet({
  channelId,
  name,
  initialPage,
  home,
  onClose,
  onClosed,
}: {
  channelId: string
  name: string
  initialPage?: ChannelSettingsPage
  home: HTMLElement | null
  onClose: () => void
  onClosed: () => void
}) {
  const replyStyle = useReplyStyleGateway()
  const scope = gatewayChannelId(channelId)
  const switchable = useWorkspaceSelector(
    (state) => selectChannel(state, channelId)?.coordinatorOn !== undefined,
  )
  const issues = useIssues().available
  const teams = useFeature("teams")
  const owned = useWorkspaceSelector(
    (state) => selectChannel(state, channelId)?.owner !== undefined,
  )
  const pages: ChannelSettingsPage[] = [
    ...(scope === undefined && !switchable && !issues ? [] : (["general"] as const)),
    "where",
    ...(replyStyle ? (["talk"] as const) : []),
    ...(teams && owned && scope !== undefined ? (["access"] as const) : []),
  ]
  const [page, setPage] = useState<ChannelSettingsPage>(() =>
    initialPage && pages.includes(initialPage) ? initialPage : (pages[0] ?? "where"),
  )
  const tabs = useRef<(HTMLButtonElement | null)[]>([])
  const panelId = useId()
  const walk = (event: React.KeyboardEvent, at: number) => {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0
    if (step === 0) return
    event.preventDefault()
    const next = (at + step + pages.length) % pages.length
    setPage(pages[next] as ChannelSettingsPage)
    tabs.current[next]?.focus()
  }
  return (
    <Dialog
      open
      container={home}
      size="full"
      className="channel-settings settings-surface"
      data-channel-settings=""
      data-channel-settings-page={page}
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      onCloseAutoFocus={(event) => {
        event.preventDefault()
        onClosed()
      }}
      title={name}
      description={
        scope === undefined ? "Defaults for every project" : "Project settings"
      }
      aside={
        <div role="tablist" aria-orientation="vertical" className="channel-settings-tabs">
          {pages.map((each, at) => (
            <button
              key={each}
              ref={(node) => {
                tabs.current[at] = node
              }}
              type="button"
              role="tab"
              className="channel-settings-tab"
              aria-selected={each === page}
              aria-controls={panelId}
              tabIndex={each === page ? 0 : -1}
              data-channel-settings-tab={each}
              onClick={() => setPage(each)}
              onKeyDown={(event) => walk(event, at)}
            >
              {pageNames[each]}
            </button>
          ))}
        </div>
      }
    >
      <div
        key={page}
        id={panelId}
        role="tabpanel"
        aria-label={pageNames[page]}
        className="channel-settings-page"
      >
        <h3 className="channel-settings-title">{pageNames[page]}</h3>
        {page === "general" ? (
          <div className="channel-settings-rows">
            <ChannelModelControl channelId={channelId} />
            <ChannelCoordinatorControl channelId={channelId} />
            <IssueSourceSetting channelId={channelId} />
          </div>
        ) : page === "where" ? (
          <WhereItRuns channelId={channelId} />
        ) : page === "access" ? (
          <ProjectAccessPage channelId={channelId} />
        ) : replyStyle ? (
          <div className="channel-settings-rows" data-channel-settings-reply-style="">
            <ReplyStyleControl channelId={scope} gateway={replyStyle} />
          </div>
        ) : null}
      </div>
    </Dialog>
  )
}

const tick = (
  <svg
    className="channel-settings-check"
    viewBox="0 0 14 14"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.6"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    <path d="M3 7.4 5.8 10 11 4" />
  </svg>
)

const stepText = {
  signIn: "Connecting to Boat. If Boat opens in your browser, finish there.",
  box: "Setting up your cloud box…",
  reach: "Starting your cloud box…",
  twin: "Getting the project ready there…",
} as const

const failedText: Record<PlaceFailure, string> = {
  signIn: "Boat sign-in didn’t finish.",
  locked: "Your saved sign-ins are locked. Unlock them, then try again.",
  box: "Boat couldn’t set up your cloud box.",
  unreachable: "Your cloud box didn’t answer.",
  twin: "Your cloud box couldn’t take the project.",
  tooLarge: "This project’s folder is too big to copy to your cloud box.",
  changed: "Where it runs changed elsewhere.",
  refused: "That cloud box isn’t yours any more.",
  lost: "Nessa didn’t answer.",
}

function workingSentence(working: readonly WorkingElsewhere[]): string {
  const parts = working.map(
    ({ place, count }) =>
      `${count} ${count === 1 ? "chat is" : "chats are"} working on ${place}`,
  )
  const all =
    parts.length > 1 ? `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}` : parts[0]
  const stays =
    working.reduce((sum, each) => sum + each.count, 0) === 1 ? "it stays" : "they stay"
  return `${all ?? ""}, and ${stays} there.`
}

function WhereItRuns({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const channel = useWorkspaceSelector((state) => selectChannel(state, channelId))
  const gatewayId = channel?.gatewayId ?? LOCAL_GATEWAY_ID
  const gateway = useWorkspaceSelector((state) => selectGateway(state, gatewayId))
  const home = useWorkspaceSelector((state) => placeOf(state.workspace, channelId))
  const switching = useWorkspaceSelector(
    (state) => state.workspace.places[channelId] ?? settledPlace,
  )
  const hereName = useWorkspaceSelector(
    (state) => selectGateway(state, LOCAL_GATEWAY_ID)?.label ?? "This Mac",
  )
  const radios = useRef<(HTMLButtonElement | null)[]>([])
  const elsewhere = gatewayId !== LOCAL_GATEWAY_ID
  const shown: Place = elsewhere
    ? gateway?.cloudBox
      ? "cloud"
      : "here"
    : shownPlace(switching, home)
  const choose = (next: Place) => {
    radios.current[next === "here" ? 0 : 1]?.focus()
    if (!elsewhere) dispatch(pickPlace({ channelId, to: next }))
  }
  const keys = (event: React.KeyboardEvent) => {
    if (!["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight"].includes(event.key)) return
    event.preventDefault()
    choose(shown === "here" ? "cloud" : "here")
  }
  const note =
    switching.phase === "moving"
      ? stepText[switching.step]
      : switching.phase === "committing"
        ? "Switching…"
        : switching.phase === "failed"
          ? (switching.said ?? failedText[switching.cause])
          : null
  const row = (place: Place, at: number, label: string, detail: React.ReactNode) => (
    <button
      ref={(node) => {
        radios.current[at] = node
      }}
      type="button"
      role="radio"
      aria-checked={shown === place}
      aria-disabled={elsewhere || undefined}
      tabIndex={shown === place ? 0 : -1}
      className="channel-settings-place"
      data-channel-place={place}
      onClick={() => choose(place)}
    >
      <span className="channel-settings-place-text">
        <span>{label}</span>
        {detail}
      </span>
      {tick}
    </button>
  )
  return (
    <div
      className="channel-settings-rows"
      data-channel-where={shown}
      data-channel-place-phase={switching.phase}
    >
      <div role="radiogroup" aria-label="Where it runs" onKeyDown={keys}>
        {row(
          "here",
          0,
          elsewhere && !gateway?.cloudBox ? (gateway?.label ?? hereName) : hereName,
          shown === "here" && channel?.folder ? (
            <span className="channel-settings-folder">{channel.folder}</span>
          ) : null,
        )}
        {row(
          "cloud",
          1,
          elsewhere && gateway?.cloudBox ? gateway.label : "Cloud box",
          <span className="channel-settings-place-detail">
            {elsewhere
              ? "Made there, so it stays there"
              : "Keeps working while your Mac sleeps"}
          </span>,
        )}
      </div>
      <div
        className="channel-settings-cloud"
        data-open={note ? "" : undefined}
        aria-live="polite"
      >
        <div>
          {note ? (
            <p className="channel-settings-status" data-channel-place-note="">
              <span>{note}</span>
              {switching.phase === "failed" ? (
                <RowAction
                  onClick={() => dispatch(retryPlace(channelId))}
                  data-place-action="retry"
                >
                  Try again
                </RowAction>
              ) : null}
            </p>
          ) : null}
        </div>
      </div>
      {switching.phase === "confirming" ? (
        <Dialog
          open
          onOpenChange={(next) => {
            if (!next) dispatch(cancelPlace(channelId))
          }}
          size="sm"
          title={
            switching.target === "cloud"
              ? "Switch to your cloud box?"
              : `Switch to ${hereName}?`
          }
          description={`${workingSentence(switching.working)} New chats will start on ${
            switching.target === "cloud" ? "your cloud box" : hereName
          }.`}
          showCloseButton={false}
          data-place-confirm=""
          footer={
            <>
              <DialogClose asChild>
                <Button variant="outline" data-place-action="cancel">
                  Cancel
                </Button>
              </DialogClose>
              <Button
                data-place-action="confirm"
                onClick={() => dispatch(confirmPlace(channelId))}
              >
                Switch
              </Button>
            </>
          }
        />
      ) : null}
    </div>
  )
}
