import type { ComponentPropsWithRef } from "react"

export const TextMessagesIcon = ({
  size = 20,
  ...props
}: Omit<ComponentPropsWithRef<"svg">, "children"> & { size?: number | string }) => (
  <svg
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 20 20"
    width={size}
    height={size}
    fill="none"
    data-whole=""
    {...props}
  >
    <rect width="20" height="20" rx="5.3" fill="#30c554" />
    <path
      fill="#fff"
      d="M10 4.4c3.5 0 6.2 2.2 6.2 5s-2.7 5-6.2 5c-.8 0-1.6-.1-2.3-.3-.6.6-1.6 1.1-2.8 1.2.5-.6.8-1.3.7-2-1.1-.9-1.8-2.3-1.8-3.9 0-2.8 2.7-5 6.2-5z"
    />
  </svg>
)
