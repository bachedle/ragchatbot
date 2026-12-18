import type { ReactNode } from 'react'

type Props = {
  children: ReactNode
  className?: string
}

export function WobblyBox({ children, className = '' }: Props) {
  return <div className={`wobbly ${className}`}>{children}</div>
}
