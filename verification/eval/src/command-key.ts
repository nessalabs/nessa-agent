import type { Page } from "playwright"
import { macUserAgent } from "../../../src/desktop/model/keyboard.ts"

export async function commandKey(page: Page): Promise<"Meta" | "Control"> {
  return macUserAgent(await page.evaluate(() => navigator.userAgent)) ? "Meta" : "Control"
}
