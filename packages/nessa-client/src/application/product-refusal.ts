import type { ProductMethods, SharedRefusal } from "../generated/product-methods.js"
import { refusalTest, type RefusalTest } from "./call-errors.js"

export const isRefusal: RefusalTest<ProductMethods, SharedRefusal> = refusalTest()
