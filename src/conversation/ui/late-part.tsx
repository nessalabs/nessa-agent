import {
  lazy,
  Suspense,
  useState,
  type ComponentProps,
  type ComponentType,
  type ReactNode,
} from "react"
import { LatePartBoundary } from "./late-part-boundary"

type PartModule<P> = { readonly default: ComponentType<P> }

export function latePart<P extends object>(
  name: string,
  importPart: () => Promise<PartModule<P>>,
) {
  let loaded: ComponentType<P> | undefined
  const load = async () => {
    const part = await importPart()
    loaded = part.default
    return part
  }
  const late = () => lazy<ComponentType<P>>(load)
  let newest = late()

  function LatePart({ part, waiting }: { part: P; waiting?: ReactNode }) {
    const [Waiting, setWaiting] = useState(() => newest)
    const Drawn = (loaded ?? Waiting) as ComponentType<P>
    return (
      <LatePartBoundary
        name={name}
        onAgain={() => {
          if (newest === Waiting) newest = late()
          setWaiting(() => newest)
        }}
      >
        <Suspense fallback={waiting ?? null}>
          <Drawn {...(part as P & ComponentProps<ComponentType<P>>)} />
        </Suspense>
      </LatePartBoundary>
    )
  }
  return { LatePart, load }
}
