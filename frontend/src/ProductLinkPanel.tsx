import { useState } from 'react'
import { extractFromUrls, parseContent } from './api'
import { WobblyBox } from './WobblyBox'
import type { ExtractedProduct, QuoteLine, SourceType } from './types'

type Row = ExtractedProduct & { keep: boolean; quantity: number }

type Props = {
  onAdd: (lines: QuoteLine[]) => void
}

const SOURCE_LABELS: Record<SourceType, string> = {
  http: 'auto',
  extension: 'tab',
  pasted_html: 'pasted',
  pasted_text: 'pasted',
  manual: 'manual',
}

function isComplete(row: Row): boolean {
  return (
    row.product_name.trim() !== '' &&
    row.price_vnd !== null &&
    row.warranty.trim() !== ''
  )
}

function toRow(product: ExtractedProduct): Row {
  return {
    ...product,
    quantity: 1,
    keep: product.status === 'ok' && product.product_name.trim() !== '',
  }
}

function PasteFallback({
  row,
  onRead,
}: {
  row: Row
  onRead: (content: string) => Promise<void>
}) {
  const [content, setContent] = useState('')
  const [busy, setBusy] = useState(false)
  const format = /<[a-z][^>]*>/i.test(content) ? 'HTML' : 'Text'
  const reason = row.http_status
    ? `HTTP ${row.http_status}`
    : (row.message || 'Could not read this page')
  return (
    <details className="paste-fallback">
      <summary>{reason} · paste the page content</summary>
      <textarea
        rows={3}
        value={content}
        onChange={(event) => setContent(event.target.value)}
        placeholder="Paste the product page text or HTML"
      />
      <div className="paste-actions">
        <span className="format-indicator">{content.trim() ? format : ''}</span>
        <button
          type="button"
          className="ghost small"
          disabled={busy || !content.trim()}
          onClick={async () => {
            setBusy(true)
            await onRead(content)
            setBusy(false)
          }}
        >
          Read pasted content
        </button>
      </div>
    </details>
  )
}

export function ProductLinkPanel({ onAdd }: Props) {
  const [links, setLinks] = useState('')
  const [rows, setRows] = useState<Row[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  async function read() {
    const urls = links
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
    if (urls.length === 0) {
      return
    }
    setBusy(true)
    setError('')
    try {
      setRows((await extractFromUrls(urls)).map(toRow))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Could not read the links')
    } finally {
      setBusy(false)
    }
  }

  function update(index: number, patch: Partial<Row>) {
    setRows(
      rows.map((row, position) => {
        if (position !== index) {
          return row
        }
        const next = { ...row, ...patch }
        if ('keep' in patch) {
          return next
        }
        return { ...next, keep: next.keep || isComplete(next) }
      }),
    )
  }

  async function readPasted(index: number, content: string) {
    const row = rows[index]
    try {
      update(index, await parseContent(row.url, content))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Could not read the pasted content')
    }
  }

  function confirmAll() {
    const lines = rows
      .filter((row) => row.keep)
      .map((row) => ({
        product_name: row.product_name,
        product_link: row.url,
        quantity: row.quantity,
        unit_price: row.price_vnd ?? 0,
        discount_percent: null,
        warranty: row.warranty || null,
      }))
    if (lines.length === 0) {
      return
    }
    onAdd(lines)
    setRows([])
    setLinks('')
  }

  return (
    <WobblyBox className="panel">
      <h2 className="panel-title">Read from product links</h2>
      <label className="field">
        <span>Product links, one per line, up to 20</span>
        <textarea
          rows={3}
          value={links}
          onChange={(event) => setLinks(event.target.value)}
          placeholder={'https://hacom.vn/...\nhttps://example.com/product'}
        />
      </label>
      <div className="row-actions">
        <button type="button" onClick={read} disabled={busy || !links.trim()}>
          {busy ? 'Reading...' : 'Read links'}
        </button>
      </div>

      {error && (
        <p className="alert" role="alert">
          {error}
        </p>
      )}

      {rows.length > 0 && (
        <>
          <table className="lines preview-table">
            <thead>
              <tr>
                <th>Keep</th>
                <th>Product</th>
                <th>Price (VND)</th>
                <th>Qty</th>
                <th>Warranty</th>
                <th>Link</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, index) => (
                <tr key={index} className={row.keep ? '' : 'is-dropped'}>
                  <td data-label="Keep">
                    <input
                      type="checkbox"
                      aria-label={`Keep line ${index + 1}`}
                      checked={row.keep}
                      onChange={(event) => update(index, { keep: event.target.checked })}
                    />
                  </td>
                  <td data-label="Product">
                    <input
                      aria-label={`Product name ${index + 1}`}
                      value={row.product_name}
                      onChange={(event) => update(index, { product_name: event.target.value })}
                      placeholder="Product name"
                    />
                    {row.sku && <span className="sku-line">SKU: {row.sku}</span>}
                    <span className={`status status-${row.status}`}>{row.status}</span>
                    <span className="status-message">{row.message}</span>
                    {(row.needs_manual_or_paste || row.status === 'failed') && (
                      <PasteFallback
                        row={row}
                        onRead={(content) => readPasted(index, content)}
                      />
                    )}
                  </td>
                  <td data-label="Price">
                    <div className="price-cell">
                      <input
                        aria-label={`Price ${index + 1}`}
                        type="number"
                        min={0}
                        value={row.price_vnd ?? ''}
                        onChange={(event) =>
                          update(index, {
                            price_vnd:
                              event.target.value === ''
                                ? null
                                : Math.max(0, Number(event.target.value)),
                          })
                        }
                      />
                      <span className="source-badge">{SOURCE_LABELS[row.source_type]}</span>
                    </div>
                  </td>
                  <td data-label="Qty">
                    <input
                      aria-label={`Quantity ${index + 1}`}
                      type="number"
                      min={1}
                      value={row.quantity}
                      onChange={(event) =>
                        update(index, { quantity: Math.max(1, Number(event.target.value)) })
                      }
                    />
                  </td>
                  <td data-label="Warranty">
                    <input
                      aria-label={`Warranty ${index + 1}`}
                      value={row.warranty}
                      onChange={(event) => update(index, { warranty: event.target.value })}
                    />
                  </td>
                  <td data-label="Link">
                    <span className="link-ellipsis" title={row.url ?? ''}>
                      {row.url ?? ''}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="row-actions">
            <button
              type="button"
              onClick={confirmAll}
              disabled={!rows.some((row) => row.keep)}
            >
              Confirm All
            </button>
          </div>
        </>
      )}
    </WobblyBox>
  )
}
