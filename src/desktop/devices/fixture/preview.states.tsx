import { flow, page, type Feature } from "@nessalabs/lightbox"

export default {
  title: "Devices/Devices",
  about:
    "How busy each machine is, and Settings › Devices with each way to add a machine or a phone.",
  widths: [1000],
} satisfies Feature

const options = { height: 760, ready: "#root > *" }
const devices = page("/devices-preview.html", options)

export const Machines = { render: page("/devices-preview.html?view=machines", options) }

export const Connected = { render: devices }

export const AddDevice = flow(devices, {
  Devices: () => {},
  "Which kind": ({ press }) => press("Add device"),
})

export const WithAnSshHost = { render: page("/devices-preview.html?ssh=list", options) }
