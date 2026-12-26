import { lazyCode } from "../../lazy/lazy-code"

export const secretStepCode = lazyCode("Key check", () => import("./secret-step-parts"))
