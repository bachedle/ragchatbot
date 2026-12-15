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
          d="M2.5 3 L97 1.5 L97.8 96.5 L3 98 Z"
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
