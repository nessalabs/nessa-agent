const screenLimits = {
  usize: {
    MAX_MARKS: ["ScreenAction/marks/maxItems"],
    MAX_PARTS: [
      "ScreenDrawing/parts/maxItems",
      "DrawingStep/hidden/maxItems",
      "DrawingStep/moved/maxItems",
      "DrawingStep/heights/maxItems",
      "DrawnMove/names/maxItems",
    ],
    MAX_STEPS: ["ScreenDrawing/steps/maxItems"],
    MAX_POINTS: ["DrawnPart/points/maxItems"],
    MAX_WORD_CHARS: [
      "DrawnPart/name/maxLength",
      "DrawnPart/word/maxLength",
      "ScreenMark/label/maxLength",
      "DrawingStep/hidden/items/maxLength",
      "DrawnMove/names/items/maxLength",
      "DrawnHeight/name/maxLength",
    ],
    MAX_STEP_CHARS: [
      "DrawingStep/text/maxLength",
      "DrawnGuess/right/maxLength",
      "DrawnGuess/low/maxLength",
      "DrawnGuess/high/maxLength",
    ],
    MAX_ROWS: ["ScreenTrips/rows/maxItems"],
    MAX_TITLE_CHARS: ["ScreenTrips/title/maxLength"],
    MAX_SOURCE_CHARS: ["ScreenTrips/source/maxLength"],
    MAX_LINE_CHARS: ["TripRow/line/maxLength"],
    MAX_ROW_CHARS: ["TripRow/text/maxLength"],
    MAX_NAME_CHARS: ["ScreenAction/name/maxLength", "ScreenClicked/name/maxLength"],
    MAX_REASON_CHARS: ["ScreenAction/reason/maxLength"],
    MAX_PICTURE_BYTES: ["ScreenPicture/size/maximum"],
    MAX_TIME_CHARS: ["TripRow/time/maxLength", "TripRow/note/maxLength"],
  },
  u32: {
    SPOTS: ["ScreenSpot/x/maximum", "ScreenSpot/y/maximum"],
    WIDTH: ["DrawnSpot/x/maximum", "DrawnMove/x/maximum", "DrawnGuess/answer/maximum"],
    HEIGHT: ["DrawnSpot/y/maximum", "DrawnMove/y/maximum", "DrawnHeight/height/maximum"],
    MAX_WITHIN: ["DrawnGuess/within/maximum"],
  },
}

const hostScreenLimits = {
  usize: {
    MAX_CLICK_NAME_CHARS: screenLimits.usize.MAX_NAME_CHARS,
    MAX_PICTURE_BYTES: screenLimits.usize.MAX_PICTURE_BYTES,
    MAX_FIELD_NAME_CHARS: ["ScreenField/app/maxLength", "SessionScreen/app/maxLength"],
    MAX_READ_CHARS: [
      "ScreenField/before/maxLength",
      "ScreenField/selected/maxLength",
      "ScreenField/after/maxLength",
    ],
  },
}

const onlyOnMacos = '#[cfg(any(test, target_os = "macos"))]\n'

const hostGates = new Map([["MAX_FIELD_NAME_CHARS", onlyOnMacos]])

export const screenLimitsRust = (schema) => limitsRust(schema, screenLimits)

export const hostScreenLimitsRust = (schema) =>
  limitsRust(schema, hostScreenLimits, hostGates)

function limitsRust(schema, all, gates = new Map()) {
  const bound = (path) => {
    const [shape, ...parts] = path.split("/")
    const found = parts.reduce((at, part) => at?.[part], schema.$defs[shape]?.properties)
    if (!Number.isSafeInteger(found)) throw new Error(`The screen has no limit ${path}`)
    return found
  }
  const limits = Object.entries(all).flatMap(([type, named]) =>
    Object.entries(named).map(([name, paths]) => {
      const [first, ...others] = paths.map(bound)
      if (others.some((other) => other !== first))
        throw new Error(`The screen's limits for ${name} disagree: ${paths.join(", ")}`)
      return `${gates.get(name) ?? ""}pub const ${name}: ${type} = ${first};\n`
    }),
  )
  return limits.join("")
}
