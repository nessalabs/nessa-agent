/**
 * Project settings › Access: who owns a made project, Change… to give it to
 * another owner, and who can use it. Every answer is the gateway's: the
 * owners it lists (`owner.choices`), the people who reach the owner
 * (`owner.people`), and whether a move lands (`owner.transfer`). Moved, the
 * index is read again, so the owner shown is the one the gateway holds.
 */
import { personName } from "../../../../conversation"
import { useCallback } from "react"
import {
  readOwnerChoices,
  readOwnerPeople,
  transferChannelOwner,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import { moveRefusal } from "../move-refusal"
import { SharedWithSection } from "../../../shares"
import { sharedHere } from "../share-people"
import {
  ProjectAccess,
  sameOwner,
  ReadFailure,
  useTeamRead,
  type OwnerChoice,
} from "../../../teams"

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
          : Promise.resolve({ people: [], complete: true }),
      // The owner is named by its key: a new object for the same owner reads nothing new.
      // eslint-disable-next-line react-hooks/exhaustive-deps
      [dispatch, gatewayId, ownerKey],
    ),
    `${gatewayId} ${ownerKey}`,
  )
  if (!channel || !owner) return null
  const shareId = sharedHere(channelId)
  if (choices.kind === "reading") return null
  if (choices.kind === "failed")
    return <ReadFailure text="Who owns it couldn’t be read." retry={choices.retry} />
  const shown: OwnerChoice[] = choices.value.map((each) => ({
    owner: each.owner,
    name: each.name ?? "Just you",
    ...(each.name === null ? {} : { people: each.people }),
    current: sameOwner(each.owner, owner),
  }))
  const reached = people
  return (
    <div className="channel-settings-rows" data-project-access={channelId}>
      <ProjectAccess
        projectName={channel.name}
        choices={shown}
        people={
          reached.kind === "read"
            ? {
                kind: "read",
                value: {
                  complete: reached.value.complete,
                  people: reached.value.people.map((person) => ({
                    principalId: person.principalId,
                    name: personName({ displayName: person.displayName }),
                    you: person.you,
                  })),
                },
              }
            : reached
        }
        refusal={moveRefusal}
        {...(shareId === undefined
          ? {}
          : {
              shared: (
                <SharedWithSection
                  work={{ kind: "channel", id: shareId }}
                  workName={channel.name}
                />
              ),
            })}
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
