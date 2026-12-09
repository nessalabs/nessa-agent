import { beforeAll } from "vitest"
import { everySurface, preloadInTurn } from "../desktop/lazy/surface-registry"

beforeAll(() => preloadInTurn(everySurface()), 30_000)
