import { localPageBounds } from "@nessa/client/internal"
import type { RequestText } from "../model/request"
import { toSend, type Checked, type Ready } from "../model/to-send"

export const readyToSend = (text: RequestText): Checked<Ready> =>
  toSend(text, localPageBounds)
