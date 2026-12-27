export const modalSelector = '[role="dialog"], [role="menu"], [aria-modal="true"]'

export function inModal(target: EventTarget | null, surface?: Element | null): boolean {
  const modal = target instanceof Element ? target.closest(modalSelector) : null
  return modal !== null && !(surface && modal.contains(surface))
}
