/** "‹ Devices": the way back from every page under Devices. */
export function BackButton({ onBack }: { onBack: () => void }) {
  return (
    <button
      type="button"
      className="devices-back"
      onClick={onBack}
      data-devices-action="back"
    >
      {back}
      Devices
    </button>
  )
}

const back = (
  <svg
    viewBox="0 0 16 16"
    width="14"
    height="14"
    aria-hidden="true"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.8"
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    <path d="M10 3 5 8l5 5" />
  </svg>
)
