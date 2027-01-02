const CUT_OFF =
  /^((re)?connecting( to .*)?(…|\.\.\.)?|starting…|not connected|this window is not connected)$/i

const cutOff = (words) =>
  words
    .filter(({ role, text }) => role === "AXStaticText" && CUT_OFF.test(text.trim()))
    .map(({ text }) => text)

const hasMessageBox = (words) =>
  words.some(({ role, text }) => role === "AXTextArea" && text === "Message")

export function whatIsWrong(window, panel) {
  const said = [...cutOff(window), ...cutOff(panel)]
  if (!hasMessageBox(window)) said.push("no message box in the window")
  if (panel.length === 0) said.push("the panel could not be read")
  return said.join(" | ")
}
