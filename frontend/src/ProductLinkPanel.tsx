import { useState } from 'react'
import { previewProducts, type PreviewEntry } from './api'
import { WobblyBox } from './WobblyBox'
import type { ProductPreview, QuoteLine } from './types'

type Row = ProductPreview & { keep: boolean }

type Props = {
  onAdd: (lines: QuoteLine[]) => void
}

function PasteFallback({ onRead }: { onRead: (content: string) => Promise<void> }) {
  const [content, setContent] = useState('')
  const [busy, setBusy] = useState(false)
  return (
    <details className="paste-fallback">
      <summary>Site blocked the crawl. Paste the page content.</summary>
      <textarea
        rows={3}
        value={content}
        onChange={(event) => setContent(event.target.value)}
        placeholder="Paste the product page text or HTML"
      />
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
    </details>
  )
}

export function ProductLinkPanel({ onAdd }: Props) {
  const [links, setLinks] = useState('')
  const [rows, setRows] = useState<Row[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  async function read() {
    const entries: PreviewEntry[] = links
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
      .map((url) => ({ url }))
    if (entries.length === 0) {
      return
    }
    setBusy(true)
    setError('')
    try {
      const previews = await previewProducts(entries)
      setRows(previews.map((preview) => ({ ...preview, keep: preview.status !== 'failed' })))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Could not read the links')
    } finally {
      setBusy(false)
    }
  }

  function update(index: number, patch: Partial<Row>) {
    setRows(rows.map((row, position) => (position === index ? { ...row, ...patch } : row)))
  }

  async function readPasted(index: number, content: string) {
    const row = rows[index]
    try {
      const [preview] = await previewProducts([
        { url: row.product_link ?? undefined, content },
      ])
      update(index, { ...preview, keep: preview.status !== 'failed' })
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Could not read the pasted content')
    }
  }

  function confirmAll() {
    const lines = rows
      .filter((row) => row.keep)
      .map((row) => ({
        product_name: row.product_name,
        product_link: row.product_link,
        quantity: row.quantity,
        unit_price: row.unit_price ?? 0,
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
                    <span className={`status status-${row.status}`}>{row.status}</span>
                    <span className="status-message">{row.message}</span>
                    {row.status === 'failed' && (
                      <PasteFallback onRead={(content) => readPasted(index, content)} />
                    )}
                  </td>
                  <td data-label="Price">
                    <input
                      aria-label={`Price ${index + 1}`}
                      type="number"
                      min={0}
                      value={row.unit_price ?? ''}
                      onChange={(event) =>
                        update(index, {
                          unit_price:
                            event.target.value === ''
                              ? null
                              : Math.max(0, Number(event.target.value)),
                        })
                      }
                    />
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
                    <span className="link-ellipsis" title={row.product_link ?? ''}>
                      {row.product_link ?? ''}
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
