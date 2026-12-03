/**
 * Project settings › Access: who owns a made project, Change… to give it to
 * another owner, and who can use it. Every answer is the gateway's: the
 * owners it lists (`owner.choices`), the people who reach the owner
 * (`owner.people`), and whether a move lands (`owner.transfer`). Moved, the
 * index is read again, so the owner shown is the one the gateway holds.
 */
import { useCallback } from "react"
import { channelFailure } from "../../application/ports"
import {
  readOwnerChoices,
  readOwnerPeople,
  transferChannelOwner,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import {
  ProjectAccess,
  sameOwner,
  useTeamRead,
  type OwnerChoice,
  type TeamPerson,
} from "../../../teams"

/** What a refused move says: the gateway's reason, in the window's words. */
function moveRefusal(error: unknown): string {
  switch (channelFailure(error)) {
    case "holds-issues":
      return "Its issues can’t move with it yet."
    case "forbidden":
      return "You’re not in that team any more."
    default:
      return "That didn’t go through. Try again."
  }
}

export function ProjectAccessPage({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const channel = useWorkspaceSelector((state) => selectChannel(state, channelId))
  const gatewayId = channel?.gatewayId ?? LOCAL_GATEWAY_ID
  const owner = channel?.owner
  const ownerKey = owner ? `${owner.kind}:${owner.id}` : ""
  const [choices, rereadChoices] = useTeamRead(
    useCallback(() => dispatch(readOwnerChoices({ gatewayId })), [dispatch, gatewayId]),
    `${gatewayId} ${ownerKey}`,
  )
  const [people] = useTeamRead(
    useCallback(
      () =>
        owner
          ? dispatch(readOwnerPeople({ gatewayId, owner }))
          : Promise.resolve([] as const),
      // The owner is named by its key: a new object for the same owner reads nothing new.
      // eslint-disable-next-line react-hooks/exhaustive-deps
      [dispatch, gatewayId, ownerKey],
    ),
    `${gatewayId} ${ownerKey}`,
  )
  if (!channel || !owner) return null
  if (choices.value === undefined)
    return (
      <p className="channel-settings-failure" role="status">
        {choices.failed ? "Who owns it couldn’t be read. Try again." : null}
      </p>
    )
  const shown: OwnerChoice[] = choices.value.map((each) => ({
    owner: each.owner,
    name: each.name ?? "Just you",
    ...(each.name === null ? {} : { people: each.people }),
    current: sameOwner(each.owner, owner),
  }))
  const reached: TeamPerson[] = (people.value ?? []).map((person) => ({
    principalId: person.principalId,
    name: person.you ? "You" : person.principalId,
  }))
  return (
    <div className="channel-settings-rows" data-project-access={channelId}>
      <ProjectAccess
        projectName={channel.name}
        choices={shown}
        people={reached}
        refusal={moveRefusal}
        onMove={async (to) => {
          try {
            await dispatch(transferChannelOwner({ channelId, to }))
          } finally {
            rereadChoices()
          }
        }}
      />
    </div>
  )
}
