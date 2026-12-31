/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type { AreaMethods as PeopleMethods } from "./areas/people/methods.js"
import type { AreaMethods as MachinesMethods } from "./areas/machines/methods.js"
import type { AreaMethods as SessionsMethods } from "./areas/sessions/methods.js"
import type { AreaMethods as WorkMethods } from "./areas/work/methods.js"
import type { AreaMethods as CloudMethods } from "./areas/cloud/methods.js"
import type { AreaMethods as DeskMethods } from "./areas/desk/methods.js"
import type { AreaMethods as ServicesMethods } from "./areas/services/methods.js"
import type { AreaMethods as DatabasesMethods } from "./areas/databases/methods.js"
import type { AreaMethods as ApisMethods } from "./areas/apis/methods.js"

/** Every product method by its wire name, with the params it takes and what it answers. Where requestId is true, the request id belongs to the call and is not among the params. Errors are the codes the method adds to the shared refusals; without them, its codes are not listed yet. A follow tells changes of the type named by change. */
export interface ProductMethods
  extends
    PeopleMethods,
    MachinesMethods,
    SessionsMethods,
    WorkMethods,
    CloudMethods,
    DeskMethods,
    ServicesMethods,
    DatabasesMethods,
    ApisMethods {}

export { sharedRefusals, type SharedRefusal } from "./areas/shared/methods.js"
