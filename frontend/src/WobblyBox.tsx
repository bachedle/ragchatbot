import type { ReactNode } from 'react'

type Props = {
  children: ReactNode
  className?: string
}

export function WobblyBox({ children, className = '' }: Props) {
  return (
    <div className={`wobbly ${className}`}>
      <svg
        className="wobbly-border"
        aria-hidden="true"
        preserveAspectRatio="none"
        viewBox="0 0 100 100"
      >
        <path
          d="M0.5 0.7 L99.5 0.4 L99.6 99.6 L0.4 99.4 Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      <div className="wobbly-content">{children}</div>
    </div>
  )
}
