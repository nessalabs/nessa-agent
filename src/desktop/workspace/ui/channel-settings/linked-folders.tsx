import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Group, ItemRow } from "../../../settings/ui/settings-controls"
import { useTeamRead } from "../../../teams"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  linkedFolderFailure,
  linkFolder,
  readLinkedFolders,
  unlinkFolder,
} from "../../adapters/store/linked-folder-commands"
import { folderName } from "../../model/folder-name"
import { linkedFolderFailureText } from "../linked-folder-failure"

export function LinkedFoldersSetting({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const [read, reread] = useTeamRead(
    useCallback(() => dispatch(readLinkedFolders(channelId)), [channelId, dispatch]),
    channelId,
  )
  const isPickable = useWorkspaceSelector(
    (state) => state.workspace.channelMaking.pickable,
  )
  const [isBusy, setBusy] = useState(false)
  const [why, setWhy] = useState<string | null>(null)
  const change = async (work: () => Promise<unknown>) => {
    setBusy(true)
    setWhy(null)
    try {
      await work()
    } catch (error) {
      console.error("Changing linked folders failed", error)
      setWhy(linkedFolderFailureText[linkedFolderFailure(error)])
    } finally {
      setBusy(false)
      reread()
    }
  }
  const unread =
    read.kind === "failed" ? read : read.kind === "read" ? read.stale : undefined
  const isRefused = !!unread && linkedFolderFailure(unread.error) === "not-allowed"
  return (
    <div data-linked-folders={channelId} aria-busy={isBusy || undefined}>
      <Group
        title="Linked folders"
        note={
          isRefused
            ? undefined
            : "Chats in this project can read and change files here, also when they run in the cloud."
        }
      >
        {isRefused ? (
          <ItemRow
            label={
              <span role="status">
                Only someone who can change this project sees its linked folders.
              </span>
            }
          />
        ) : null}
        {read.kind === "failed" && !isRefused ? (
          <Unread text="Linked folders couldn’t be read." retry={read.retry} />
        ) : null}
        {read.kind === "read" && read.stale && !isRefused ? (
          <Unread
            text="Linked folders couldn’t be read again. This list may be old."
            retry={read.stale.retry}
          />
        ) : null}
        {read.kind === "read" && !isRefused
          ? read.value.map((path) => (
              <ItemRow
                key={path}
                label={folderName(path)}
                detail={path}
                data-linked-folder={path}
                control={
                  <Button
                    variant="tinted"
                    size="28"
                    disabled={isBusy}
                    aria-label={`Unlink ${folderName(path)}`}
                    onClick={() =>
                      void change(() => dispatch(unlinkFolder({ channelId, path })))
                    }
                  >
                    Unlink
                  </Button>
                }
              />
            ))
          : null}
        {isPickable && !isRefused ? (
          <ItemRow
            label="Link a folder"
            control={
              <Button
                variant="tinted"
                size="28"
                disabled={isBusy}
                data-link-folder=""
                onClick={() => void change(() => dispatch(linkFolder(channelId)))}
              >
                Choose…
              </Button>
            }
          />
        ) : null}
      </Group>
      {why ? (
        <p role="alert" className="channel-settings-failure">
          {why}
        </p>
      ) : null}
    </div>
  )
}

function Unread({ text, retry }: { text: string; retry: () => void }) {
  return (
    <ItemRow
      label={<span role="status">{text}</span>}
      control={
        <Button variant="tinted" size="28" onClick={retry}>
          Try again
        </Button>
      }
    />
  )
}
