import { UPDATE_TAB_ID, type UpdateTab as Tab } from "../application/update-surface"

export function UpdateTab({ tab, onRetry }: { tab: Tab; onRetry: () => void }) {
  const measured = tab.progress.kind === "downloading" ? tab.progress.percent : null
  return (
    <div
      className="nessa-update-tab"
      role="tabpanel"
      id={`chat-tab-panel-${UPDATE_TAB_ID}`}
      aria-label={`Update ${tab.to}`}
    >
      <div className="nessa-update-pane">
        <p className="nessa-update-versions">
          {tab.from} <span aria-hidden="true">→</span>
          <span className="sr-only">to</span> {tab.to}
        </p>
        <p className="nessa-update-headline">{tab.headline}</p>
        {tab.notes.title !== null && (
          <p className="nessa-update-release-title">{tab.notes.title}</p>
        )}
        {tab.notes.points.length > 0 && (
          <ul className="nessa-update-notes">
            {tab.notes.points.map((point) => (
              <li key={point}>{point}</li>
            ))}
          </ul>
        )}
        {tab.notes.empty && <p className="nessa-update-empty">{tab.notes.empty}</p>}

        <div className="nessa-update-foot">
          {tab.progress.kind === "failed" ? (
            <div className="nessa-update-refused">
              <p role="alert">{tab.progress.statement}</p>
              <button
                type="button"
                onClick={onRetry}
                aria-label={tab.progress.retryLabel}
                className="nessa-update-retry"
              >
                Retry
              </button>
            </div>
          ) : (
            <>
              <div
                className="nessa-update-track"
                role="progressbar"
                aria-label={`Downloading update ${tab.to}`}
                aria-valuemin={measured === null ? undefined : 0}
                aria-valuemax={measured === null ? undefined : 100}
                aria-valuenow={measured === null ? undefined : measured}
                aria-valuetext={measured === null ? undefined : `${measured}%`}
              >
                <div
                  className="nessa-update-fill"
                  data-unmeasured={measured === null || undefined}
                  style={measured === null ? undefined : { width: `${measured}%` }}
                />
              </div>
              <p className="nessa-update-progress-line">
                <span>{tab.progress.label}</span>
                {measured !== null && (
                  <span className="nessa-update-percent">{measured}%</span>
                )}
              </p>
            </>
          )}
        </div>
      </div>
    </div>
  )
}
