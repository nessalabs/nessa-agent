import { memo } from "react"
import { shallowEqual } from "react-redux"
import { selectChannel as chooseChannel } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChannel,
  selectChannelActivity,
  selectView,
} from "../../adapters/store/selectors"
import { ChannelSettingsButton } from "../channel-settings/channel-settings"
import { usePageInFront } from "../chrome/sidebar-view"
import { SidebarRow } from "./sidebar-row"
import { useOverviewQuiet } from "./overview-quiet"

export const ChannelRow = memo(function ChannelRow({ channelId }: { channelId: string }) {
  const dispatch = useWorkspaceDispatch()
  const channel = useWorkspaceSelector((state) => selectChannel(state, channelId))
  const page = usePageInFront()
  const active =
    useWorkspaceSelector((state) => selectView(state).channelId === channelId) && !page
  const quiet = useOverviewQuiet()
  const activity = useWorkspaceSelector(
    (state) => selectChannelActivity(state, channelId),
    shallowEqual,
  )
  if (!channel) return null
  return (
    <SidebarRow
      icon={channel.private ? "privateChannel" : "channel"}
      label={channel.name}
      title={channel.topic}
      active={active}
      current={active && !quiet}
      unread={activity.unread}
      badge={activity.waiting}
      badgeTone="needs"
      running={activity.running}
      actions={<ChannelSettingsButton channelId={channel.id} name={channel.name} />}
      onClick={() => dispatch(chooseChannel({ channelId }))}
    />
  )
})
