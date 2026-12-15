import type { QuoteLine } from './types'

// Mirrors the Rust rule in src/quote.rs. The server total is authoritative.
export function lineSubtotal(line: QuoteLine): number {
  return line.quantity * line.unit_price
}

export function lineDiscount(line: QuoteLine): number {
  const percent = Math.min(Math.max(line.discount_percent ?? 0, 0), 100)
  return Math.floor((lineSubtotal(line) * percent) / 100)
}

export function lineTotal(line: QuoteLine): number {
  return lineSubtotal(line) - lineDiscount(line)
}

export function quoteTotal(lines: QuoteLine[]): number {
  return lines.reduce((sum, line) => sum + lineTotal(line), 0)
}

const vnd = new Intl.NumberFormat('vi-VN')

export function formatVnd(value: number): string {
  return vnd.format(value)
}
