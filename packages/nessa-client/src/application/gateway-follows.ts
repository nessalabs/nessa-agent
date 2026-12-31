import {
  ProductEvent,
  ProductMethod,
  type FollowsChanged,
  type FollowsEnded,
} from "../generated/product.js"
import { checkedEvent, productListsCode } from "../protocol/product-shape.js"
import { ConnectionFollows, type FollowsParts } from "./connection-follows.js"

export const gatewayFollows = (
  parts: Pick<FollowsParts, "connection" | "clock" | "chance" | "answerWithinMs">,
): ConnectionFollows =>
  new ConnectionFollows({
    ...parts,
    listsCode: productListsCode,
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
