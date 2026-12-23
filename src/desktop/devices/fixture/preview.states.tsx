import { flow, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Devices/Devices",
  about:
    "The Devices page on sample machines, phones and clouds, and each way to add one.",
  widths: [1000],
} satisfies Feature

const options = { height: 760, ready: "#root > *" }
const devices = page("/devices-preview.html", options)

export const Connected = { render: devices }

export const AddDevice = flow(devices, {
  Devices: () => {},
  "Which kind": ({ press }) => press("Add device"),
})

export const WithAnSshHost = { render: page("/devices-preview.html?ssh=list", options) }
