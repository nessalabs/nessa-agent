import { describe, expect, it } from "vitest"
import { recipientOf } from "./recipient"

const satish = { to: "Satish", address: "+16045550142" }

describe("who a message goes to", () => {
  it("[CHATVIEW-042|test|contacts-say-who] takes the name and the picture from Contacts", () => {
    expect(
      recipientOf(satish, { complete: true, names: ["Satish Kumar"], picture: "data:," }),
    ).toEqual({
      name: "Satish Kumar",
      address: "+1 (604) 555-0142",
      picture: "data:,",
    })
  })

  it("[CHATVIEW-042|test|nobody-has-it] says when Contacts has nobody or several people", () => {
    const { name, note } = recipientOf(satish, { complete: true, names: [] })
    expect([name, note]).toEqual(["Satish", "Not in your Contacts"])
    const unnamed = { complete: true, names: [satish.address], picture: "data:," }
    expect(recipientOf(satish, unnamed)).toEqual({
      name: "Satish",
      address: "+1 (604) 555-0142",
      note: "No name in your Contacts",
      picture: "data:,",
    })
    expect(recipientOf(satish, { complete: true, names: ["Di Lee", "Ed Lee"] })).toEqual({
      name: "Satish",
      address: "+1 (604) 555-0142",
      note: "Di Lee or Ed Lee",
    })
    const more = recipientOf(satish, { complete: false, names: ["Di Lee", "Ed Lee"] })
    expect(more.note).toBe("Di Lee or Ed Lee or others")
  })

  it("[CHATVIEW-042|test|not-known-yet] shows what the agent wrote until Contacts answered", () => {
    expect(recipientOf(satish, undefined).address).toBe("+1 (604) 555-0142")
    expect(recipientOf({ to: "Mia", address: "mia@nessa.example" }, undefined)).toEqual({
      name: "Mia",
      address: "mia@nessa.example",
    })
    expect(recipientOf({ to: "#launch in Slack" }, undefined)).toEqual({
      name: "#launch in Slack",
    })
  })
})
