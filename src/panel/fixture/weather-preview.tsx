import { flightNames, sampleView } from "./weather-samples"
import { ChatPreview } from "./chat-preview"

export function WeatherPreview({ name }: { name: string }) {
  const isFlight = flightNames.includes(name)
  return (
    <ChatPreview
      asked={isFlight ? "when does Maya land?" : "will I get wet biking home?"}
      answered={
        isFlight ? "The flight is on its way." : "Leave soon and you’ll stay dry."
      }
      running={false}
      shows={{ views: [sampleView(name)] }}
    />
  )
}
