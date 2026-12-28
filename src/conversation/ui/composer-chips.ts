import {
  fileChip,
  githubChips,
  skillChip,
  type ChipRule,
} from "@nessa-ui/react/chat-composer-chips"

export const composerChips: readonly ChipRule[] = [...githubChips, skillChip, fileChip]
