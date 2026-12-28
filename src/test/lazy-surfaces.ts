import { beforeAll } from "vitest"
import { everySurface, preloadInTurn } from "../desktop/lazy/surface-registry"

const browserOnly: ReadonlySet<string> = new Set(["Message editor"])

beforeAll(
  () => preloadInTurn(everySurface().filter((surface) => !browserOnly.has(surface.name))),
  30_000,
)
