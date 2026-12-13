import type { ComposerAccessModeValue } from "@nessa-ui/react/composer-access-mode"
import type { AccessMode } from "../workspace/model/access"

const shieldValue: Record<AccessMode, ComposerAccessModeValue> = {
  ask: "ask-approval",
  auto: "auto-approval",
  full: "full-access",
}

const accessMode: Record<ComposerAccessModeValue, AccessMode> = {
  "ask-approval": "ask",
  "auto-approval": "auto",
  "full-access": "full",
}

export function shieldFor(mode: AccessMode): ComposerAccessModeValue {
  return shieldValue[mode]
}

export function accessFor(value: ComposerAccessModeValue): AccessMode {
  return accessMode[value]
}
