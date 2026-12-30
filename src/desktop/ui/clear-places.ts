import { createContext, useCallback, useContext } from "react"

export class ClearPlaces {
  private readonly places = new Set<HTMLElement>()
  private readonly listeners = new Set<() => void>()

  keep(place: HTMLElement): () => void {
    this.places.add(place)
    this.changed()
    return () => {
      this.places.delete(place)
      this.changed()
    }
  }

  all(): readonly HTMLElement[] {
    return [...this.places]
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener)
    return () => void this.listeners.delete(listener)
  }

  private changed(): void {
    for (const listener of this.listeners) listener()
  }
}

export const ClearPlacesContext = createContext<ClearPlaces | null>(null)

export function useKeptClear(): (place: HTMLElement | null) => (() => void) | undefined {
  const places = useContext(ClearPlacesContext)
  return useCallback((place) => (place ? places?.keep(place) : undefined), [places])
}
