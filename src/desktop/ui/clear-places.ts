import { createContext, useCallback, useContext, useLayoutEffect } from "react"
import type { RefObject } from "react"

export class ClearPlaces {
  private readonly places = new Set<Element>()

  keep(place: Element): () => void {
    this.places.add(place)
    return () => void this.places.delete(place)
  }

  all(): readonly Element[] {
    return [...this.places]
  }
}

export const ClearPlacesContext = createContext<ClearPlaces | null>(null)

export function useKeptClear(): (place: Element | null) => (() => void) | undefined {
  const places = useContext(ClearPlacesContext)
  return useCallback((place) => (place ? places?.keep(place) : undefined), [places])
}

export function useFieldKeptClear(field: RefObject<Element | null>): void {
  const places = useContext(ClearPlacesContext)
  useLayoutEffect(() => {
    const box = field.current
    const around = box?.closest("form") ?? box?.parentElement
    return around ? places?.keep(around) : undefined
  })
}
