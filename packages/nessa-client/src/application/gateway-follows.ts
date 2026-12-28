import { productMethodRules } from "../generated/product-method-rules.js"
import { sharedRefusals } from "../generated/product-methods.js"
import {
  ProductEvent,
  ProductMethod,
  type FollowsChanged,
  type FollowsEnded,
} from "../generated/product.js"
import { checkedEvent } from "../protocol/product-shape.js"
import { ConnectionFollows, type FollowsParts } from "./connection-follows.js"

export const gatewayFollows = (
  parts: Pick<FollowsParts, "connection" | "clock" | "chance" | "answerWithinMs">,
): ConnectionFollows =>
  new ConnectionFollows({
    ...parts,
    rules: productMethodRules,
    sharedRefusals,
    words: {
      changed: ProductEvent.FollowsChanged,
      ended: ProductEvent.FollowsEnded,
      stop: ProductMethod.FollowsStop,
    },
    readChanged: (payload) =>
      checkedEvent(ProductEvent.FollowsChanged, payload) as FollowsChanged,
    readEnded: (payload) =>
      checkedEvent(ProductEvent.FollowsEnded, payload) as FollowsEnded,
  })
