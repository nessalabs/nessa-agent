import { useEffect, useMemo, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import type { WidgetState } from "../model/widget-state"
import type {
  NativeWidgetPlugin,
  SessionAccessoryProps,
  WidgetViewProps,
} from "../ui/plugin"
import { sampleState, sampleWidgets, samplePluginId } from "./sample-widgets"
import "./sample-plugin.css"

const steps = ["Read the case", "Try a change", "Measure it"] as const

function PlaceSize({ context }: { context: WidgetViewProps["context"] }) {
  const size = context.size
  return (
    <output
      className="sample-size"
      data-sample-size={size ? `${size.width}x${size.height}` : ""}
    >
      {size ? `${size.width} × ${size.height}` : "Not laid out"}
    </output>
  )
}

function SampleView({ id, place, host, context }: WidgetViewProps) {
  const [detail, setDetail] = useState<number | null>(null)
  useEffect(() => {
    if (detail === null) return
    return host.onEscape(() => setDetail(null))
  }, [detail, host])
  if (id === sampleWidgets.notes.id)
    return (
      <section className="sample-view" data-sample-view={id}>
        <PlaceSize context={context} />
        <h2>Sample notes</h2>
        <p>Opened beside the conversation by the sample trail.</p>
      </section>
    )
  return (
    <section className="sample-view" data-sample-view={id}>
      <PlaceSize context={context} />
      {detail === null ? (
        <>
          <h2>Sample trail</h2>
          <ol className="sample-steps">
            {steps.map((step, index) => (
              <li key={step}>
                <Button
                  size="sm"
                  variant="ghost"
                  data-sample-step={index}
                  onClick={() => setDetail(index)}
                >
                  {step}
                </Button>
              </li>
            ))}
          </ol>
          <div className="sample-actions">
            {place === "panel" ? (
              <Button size="sm" variant="ghost" onClick={() => host.open("window")}>
                Open in window
              </Button>
            ) : (
              <Button size="sm" variant="ghost" onClick={() => host.open("panel")}>
                Open in the Panel
              </Button>
            )}
            <Button
              size="sm"
              variant="ghost"
              onClick={() => host.openWidget(sampleWidgets.notes, "panel")}
            >
              Open Notes
            </Button>
          </div>
        </>
      ) : (
        <div className="sample-detail" data-sample-detail={detail}>
          <Button
            size="sm"
            variant="ghost"
            autoFocus
            data-sample-back
            onClick={() => setDetail(null)}
          >
            Back
          </Button>
          <h2>{steps[detail]}</h2>
          <p>A detail of the trail. Escape, or Back, steps out of it.</p>
        </div>
      )}
    </section>
  )
}

function SampleCard({ id, host, context }: WidgetViewProps) {
  return (
    <div className="sample-card" data-sample-card>
      <PlaceSize context={context} />
      <span>{id === sampleWidgets.notes.id ? "Sample notes" : "Sample trail"}</span>
      <Button size="sm" variant="ghost" onClick={() => host.open("panel")}>
        Open
      </Button>
      <Button size="sm" variant="ghost" onClick={() => host.open("window")}>
        Open in window
      </Button>
    </div>
  )
}

function sampleAccessory(origin: string) {
  return function SampleAccessory({ sessionId, openWidget }: SessionAccessoryProps) {
    if (sessionId !== origin) return null
    return (
      <Button
        size="sm"
        variant="ghost"
        data-sample-accessory
        onClick={() => openWidget(sampleWidgets.notes, "panel")}
      >
        Notes
      </Button>
    )
  }
}

export function samplePlugin(origin: string): NativeWidgetPlugin {
  return {
    kind: "native",
    id: samplePluginId,
    name: "Sample",
    useWidget: function useSampleWidget(id: string): WidgetState {
      return useMemo(() => sampleState(id, origin), [id])
    },
    views: { panel: SampleView, window: SampleView, inline: SampleCard },
    readsHostSize: true,
    SessionAccessory: sampleAccessory(origin),
  }
}
