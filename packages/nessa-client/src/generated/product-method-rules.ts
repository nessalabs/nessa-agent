/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
import type { ProductMethodRule } from "./areas/shared/method-rules.js"
import { areaMethodRules as peopleMethodRules } from "./areas/people/method-rules.js"
import { areaMethodRules as machinesMethodRules } from "./areas/machines/method-rules.js"
import { areaMethodRules as sessionsMethodRules } from "./areas/sessions/method-rules.js"
import { areaMethodRules as workMethodRules } from "./areas/work/method-rules.js"
import { areaMethodRules as cloudMethodRules } from "./areas/cloud/method-rules.js"
import { areaMethodRules as deskMethodRules } from "./areas/desk/method-rules.js"
import { areaMethodRules as servicesMethodRules } from "./areas/services/method-rules.js"
import { areaMethodRules as databasesMethodRules } from "./areas/databases/method-rules.js"
import { areaMethodRules as apisMethodRules } from "./areas/apis/method-rules.js"

export {
  productTimeLimits,
  type ProductMethodRule,
  type ProductTimeLimit,
} from "./areas/shared/method-rules.js"

/** A method missing here changes something, may happen twice when repeated and takes no request id. Its errors are not listed yet, and it has the ordinary time. */
export const productMethodRules: { readonly [method: string]: ProductMethodRule } = {
  ...peopleMethodRules,
  ...machinesMethodRules,
  ...sessionsMethodRules,
  ...workMethodRules,
  ...cloudMethodRules,
  ...deskMethodRules,
  ...servicesMethodRules,
  ...databasesMethodRules,
  ...apisMethodRules,
}
