import { useRef, type KeyboardEvent, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import {
  cancelPlace,
  confirmPlace,
  pickPlace,
  placeOf,
  retryPlace,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel, selectGateway } from "../../adapters/store/selectors"
import { cloudProvider } from "../../../clouds/model/clouds"
import type { CloudKind } from "../../model/cloud-box"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import {
  settledPlace,
  shownPlace,
  type Place,
  type PlaceFailure,
  type WorkingElsewhere,
} from "../../model/project-place"
import { CloudArt, DeviceArt, PlaceMark, type PlaceMarkKind } from "./place-art"

const stepText = {
  signIn: "Connecting to your cloud. If a page opens in your browser, finish there.",
  box: "Setting up your cloud box…",
  reach: "Starting your cloud box…",
  twin: "Getting the project ready there…",
} as const

const shortStep = {
  signIn: "Connecting…",
  box: "Setting up…",
  reach: "Starting…",
  twin: "Getting the project ready…",
} as const

const failedText = (cloud: string): Record<PlaceFailure, string> => ({
  signIn: `${cloud} sign-in didn’t finish.`,
  notConnected: `${cloud} isn’t connected. Connect it in Devices first.`,
  locked: "Your saved sign-ins are locked. Unlock them first.",
  box: `${cloud} couldn’t set up your cloud box.`,
  unreachable: "Your cloud box didn’t answer.",
  twin: "Your cloud box couldn’t take the project.",
  tooLarge: "This project’s folder is too big to copy to your cloud box.",
  changed: "Where it runs changed elsewhere.",
  refused: "That cloud box isn’t yours any more.",
  lost: "Nessa didn’t answer.",
})

const cloudName = (cloud: CloudKind | undefined) =>
  cloud ? cloudProvider(cloud).name : "Your cloud"

function folderNameAt(folder: string): number {
  return Math.max(0, folder.search(/[/\\][^/\\]+[/\\]?$/))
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

export function WhereItRuns({ channelId }: { channelId: string }) {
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
  const failedAt = switching.phase === "failed" ? switching.target : undefined
  const choose = (next: Place) => {
    radios.current[next === "here" ? 0 : 1]?.focus()
    if (elsewhere) return
    dispatch(
      failedAt === next ? retryPlace(channelId) : pickPlace({ channelId, to: next }),
    )
  }
  const keys = (event: KeyboardEvent) => {
    if (!["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight"].includes(event.key)) return
    event.preventDefault()
    choose(shown === "here" ? "cloud" : "here")
  }
  const working = switching.phase === "moving" || switching.phase === "committing"
  const failed =
    switching.phase === "failed"
      ? (switching.said ?? failedText(cloudName(switching.cloud))[switching.cause])
      : null
  const note =
    switching.phase === "moving"
      ? stepText[switching.step]
      : switching.phase === "committing"
        ? "Switching…"
        : failed
  const doing =
    switching.phase === "moving"
      ? shortStep[switching.step]
      : switching.phase === "committing"
        ? "Switching…"
        : null
  const card = (
    place: Place,
    at: number,
    { label, detail, art }: { label: string; detail: ReactNode; art: ReactNode },
  ) => {
    const target = "target" in switching && switching.target === place
    const mark: PlaceMarkKind =
      failedAt === place
        ? "again"
        : working && target
          ? "working"
          : shown === place
            ? "on"
            : "off"
    return (
      <button
        ref={(node) => {
          radios.current[at] = node
        }}
        type="button"
        role="radio"
        aria-checked={shown === place}
        aria-disabled={elsewhere || undefined}
        tabIndex={shown === place ? 0 : -1}
        className="project-place"
        data-channel-place={place}
        data-place-action={failedAt === place ? "retry" : undefined}
        onClick={() => choose(place)}
      >
        <span className="project-place-art">{art}</span>
        <span className="project-place-text">
          <span className="project-place-name">{label}</span>
          {failedAt === place ? (
            <span className="project-place-detail">{failed} Try again.</span>
          ) : target && doing ? (
            <span className="project-place-detail" key={doing} data-doing="">
              {doing}
            </span>
          ) : (
            detail
          )}
        </span>
        <PlaceMark kind={mark} />
      </button>
    )
  }
  const step =
    switching.phase === "moving" && switching.target === "cloud" ? switching.step : null
  return (
    <div data-channel-where={shown} data-channel-place-phase={switching.phase}>
      <div
        role="radiogroup"
        aria-label="Where it runs"
        className="project-places"
        onKeyDown={keys}
      >
        {card("here", 0, {
          label:
            elsewhere && !gateway?.cloudBox ? (gateway?.label ?? hereName) : hereName,
          detail:
            shown === "here" && channel?.folder ? (
              <span className="project-place-folder" title={channel.folder}>
                <span>{channel.folder.slice(0, folderNameAt(channel.folder))}</span>
                <span>{channel.folder.slice(folderNameAt(channel.folder))}</span>
              </span>
            ) : null,
          art: <DeviceArt />,
        })}
        {card("cloud", 1, {
          label: elsewhere && gateway?.cloudBox ? gateway.label : "Cloud box",
          detail: (
            <span className="project-place-detail">
              {elsewhere
                ? "Made there, so it stays there"
                : "Works while your Mac sleeps"}
            </span>
          ),
          art: <CloudArt lit={shown === "cloud" && !working} step={step} />,
        })}
      </div>
      <p className="project-place-note" role="status" data-channel-place-note="">
        {note}
      </p>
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
