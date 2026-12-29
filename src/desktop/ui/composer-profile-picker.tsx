import { useClearsComposer } from "./clears-composer"
import { AgentMark } from "../../onboarding/ui/agent-mark"
import { agentName } from "../workspace/model/workspace-index"
import type { ChatProfile } from "../workspace/model/team-chat-profile"
import { DesktopIcon } from "./icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from "./menu"
import { tooltip } from "./tooltip"

export interface ComposerProfile {
  readonly profiles: readonly ChatProfile[] | "failed" | undefined
  readonly shown: ChatProfile | undefined
  readonly sendsUnshown: boolean
  readonly open: boolean
  readonly onOpenChange: (open: boolean) => void
  readonly onAsk: (resume: () => void) => void
  readonly onPick: (profileId: string) => void
  readonly onManage?: () => void
}

function ProfileMark({ profile }: { profile: ChatProfile }) {
  return (
    <span className="desktop-provider-mark">
      <AgentMark id={profile.agent} name={agentName(profile.agent)} />
    </span>
  )
}

export function ComposerProfilePicker({
  profile,
  side: asked,
  align,
}: {
  profile: ComposerProfile
  side: "top" | "bottom"
  align: "start" | "end"
}) {
  const { profiles, shown, open, onOpenChange, onPick, onManage } = profile
  const { trigger, side, sideOffset } = useClearsComposer(open, asked)
  return (
    <DropdownMenu open={open} onOpenChange={onOpenChange}>
      <DropdownMenuTrigger asChild>
        <button
          ref={trigger}
          type="button"
          className="desktop-chip desktop-chip-model desktop-chip-profile"
          data-profile-picker=""
          data-unchosen={shown ? undefined : ""}
          aria-label={shown ? `Profile: ${shown.name}` : "Choose a profile"}
          {...tooltip(shown ? "Profile" : "Choose a profile", { side: "above" })}
        >
          {shown ? <ProfileMark profile={shown} /> : null}
          <span>{shown ? shown.name : "Profile"}</span>
          <DesktopIcon name="chevronDown" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        side={side}
        align={align}
        sideOffset={sideOffset}
        className="desktop-profile-menu"
      >
        {profiles === undefined ? null : profiles === "failed" ? (
          <MenuItem disabled>Can’t read profiles</MenuItem>
        ) : profiles.length === 0 ? (
          <MenuItem disabled>No profiles to use</MenuItem>
        ) : (
          <MenuRadioGroup value={shown?.id ?? ""} onValueChange={onPick}>
            {profiles.map((each) => (
              <MenuRadioItem key={each.id} value={each.id} data-profile={each.id}>
                <ProfileMark profile={each} />
                {each.name}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        )}
        {onManage ? (
          <>
            {profiles === undefined ? null : <MenuSeparator />}
            <MenuItem onSelect={onManage}>Manage profiles…</MenuItem>
          </>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
