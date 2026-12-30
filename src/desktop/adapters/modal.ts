export const modalSelector = '[role="dialog"], [role="menu"], [aria-modal="true"]'

export function inModal(target: EventTarget | null, surface?: Element | null): boolean {
  const modal = target instanceof Element ? target.closest(modalSelector) : null
  return modal !== null && !(surface && modal.contains(surface))
}

const layerSelector = `${modalSelector}, [role="alertdialog"], [role="listbox"]`

export function isInLayerOf(target: EventTarget | null, element: Element): boolean {
  if (!(target instanceof Element)) return false
  return target.closest(layerSelector) === element.closest(layerSelector)
}
