import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { requireVendor } from "./ensure-nessa-ui.mjs"

export default function vendorAtPin() {
  requireVendor({ root: resolve(dirname(fileURLToPath(import.meta.url)), "..") })
}
