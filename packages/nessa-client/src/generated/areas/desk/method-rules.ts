/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
import type { ProductMethodRule } from "../shared/method-rules.js"

export const areaMethodRules: { readonly [method: string]: ProductMethodRule } = {
  "connection.get": { changes: false, repeat: "safe", requestId: false },
  "gateway.getHealth": { changes: false, repeat: "safe", requestId: false },
  "gateway.getReach": { changes: false, repeat: "safe", requestId: false },
  "gateway.getActivity": { changes: false, repeat: "safe", requestId: false },
  "follows.stop": { changes: false, repeat: "safe", requestId: false },
  "gateway.setAutoContinue": { changes: true, repeat: "once", requestId: true },
  "window.answerScreen": { changes: true, repeat: "once", requestId: true },
  "window.get": { changes: false, repeat: "safe", requestId: false },
  "terminals.open": { changes: true, repeat: "once", requestId: true },
  "terminals.list": { changes: false, repeat: "safe", requestId: false },
  "terminals.getHistory": { changes: false, repeat: "safe", requestId: false },
  "terminals.getText": { changes: false, repeat: "safe", requestId: false },
  "terminals.close": { changes: true, repeat: "safe", requestId: false },
  "terminals.getResumeSettings": { changes: false, repeat: "safe", requestId: false },
  "localPages.request": {
    changes: true,
    repeat: "once",
    requestId: true,
    answeredWithin: { ms: 40000 },
  },
  "localPages.read": { changes: false, repeat: "safe", requestId: false },
  "window.publishBrowserPages": { changes: true, repeat: "once", requestId: true },
  "browserPages.list": { changes: false, repeat: "safe", requestId: false },
  "bookmarks.list": { changes: false, repeat: "safe", requestId: false },
  "bookmarks.follow": { changes: false, repeat: "safe", requestId: false },
  "bookmarks.change": { changes: true, repeat: "remembered", requestId: true },
  "reminders.list": { changes: false, repeat: "safe", requestId: false },
  "reminders.follow": { changes: false, repeat: "safe", requestId: false },
  "reminders.set": { changes: true, repeat: "remembered", requestId: true },
  "reminders.delete": { changes: true, repeat: "remembered", requestId: true },
  "window.followAgentTabs": { changes: false, repeat: "safe", requestId: false },
}
