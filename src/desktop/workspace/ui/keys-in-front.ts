import { underCover } from "../../ui/cover"
import { selectWorkspaceKeysSuspended } from "../adapters/store/selectors"

export function keysReach(
  element: Element | null,
  state: Parameters<typeof selectWorkspaceKeysSuspended>[0],
): boolean {
  return (
    element !== null &&
    !underCover(element) &&
    document.querySelector('[aria-modal="true"]') === null &&
    !selectWorkspaceKeysSuspended(state)
  )
}
