import { useState, type FormEvent } from 'react'
import { lookupInventory } from './api'
import { WobblyBox } from './WobblyBox'
import type { InventoryLookup, QuoteLine } from './types'

type Props = {
  onAdd: (line: QuoteLine) => void
}

function formatQty(value: number) {
  return value.toLocaleString('vi-VN')
}

export function InventoryPanel({ onAdd }: Props) {
  const [token, setToken] = useState('')
  const [sku, setSku] = useState('')
  const [lookup, setLookup] = useState<InventoryLookup | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [price, setPrice] = useState(0)
  const [quantity, setQuantity] = useState(1)
  const [warranty, setWarranty] = useState('')

  async function findSku(event: FormEvent) {
    event.preventDefault()
    if (!sku.trim()) {
      return
    }
    setBusy(true)
    setError('')
    setLookup(null)
    try {
      const result = await lookupInventory(sku.trim(), token.trim() || undefined)
      setLookup(result)
      if (result.item) {
        setPrice(result.item.price)
        setQuantity(1)
        setWarranty(result.item.warranty ?? '')
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'SKU lookup failed')
    } finally {
      setBusy(false)
    }
  }

  const item = lookup?.item
  const maxStock = item ? Math.floor(item.on_hand) : 0

  function addToQuote() {
    if (!item || maxStock < 1) {
      return
    }
    onAdd({
      product_name: item.product_name,
      sku: item.sku,
      quantity: Math.min(maxStock, Math.max(1, quantity)),
      unit_price: Math.max(0, price),
      discount_percent: null,
      warranty: warranty.trim() || null,
      max_quantity: maxStock,
    })
    setSku('')
    setLookup(null)
  }

  return (
    <WobblyBox className="panel inventory-panel">
      <h2 className="panel-title">Inventory &amp; SKU lookup</h2>
      <p className="source">
        Look up a SKU live from HACOM POS to get product, price, warranty and Gò Vấp stock.
      </p>

      <div className="inventory-actions">
        <label className="field">
          <span>POS token (optional, uses HACOM_POS_TOKEN from .env when blank)</span>
          <input
            type="password"
            autoComplete="off"
            value={token}
            onChange={(event) => setToken(event.target.value)}
            placeholder="Paste token for this lookup only"
          />
        </label>
      </div>

      <form className="inventory-actions" onSubmit={findSku}>
        <label className="field">
          <span>SKU</span>
          <input
            value={sku}
            onChange={(event) => setSku(event.target.value)}
            placeholder="e.g. CPUI0525"
          />
        </label>
        <button type="submit" disabled={busy || !sku.trim()}>
          {busy ? 'Looking up...' : 'Look up SKU'}
        </button>
      </form>

      {error && (
        <p className="alert" role="alert">
          {error}
        </p>
      )}

      {lookup && !item && (
        <p className="empty">No SKU matches {lookup.sku} at HACOM Gò Vấp.</p>
      )}

      {item && (
        <div className="inventory-result">
          <h3>{item.product_name}</h3>
          <p className="sku">
            {item.sku}
            {item.unit && ` · ${item.unit}`}
          </p>
          <p>
            On hand <strong>{formatQty(item.on_hand)}</strong>
            {item.warehouse_name &&
              ` at ${item.warehouse_name}${item.warehouse_code ? ` (${item.warehouse_code})` : ''}`}
          </p>

          {maxStock < 1 ? (
            <p className="alert">Out of stock at this branch.</p>
          ) : (
            <>
              <div className="field-grid inventory-add">
                <label className="field">
                  <span>Unit price (VND)</span>
                  <input
                    type="number"
                    min={0}
                    value={price}
                    onChange={(event) =>
                      setPrice(Math.max(0, Number(event.target.value)))
                    }
                  />
                </label>
                <label className="field">
                  <span>Quantity (max {maxStock})</span>
                  <input
                    type="number"
                    min={1}
                    max={maxStock}
                    value={quantity}
                    onChange={(event) =>
                      setQuantity(
                        Math.min(maxStock, Math.max(1, Number(event.target.value))),
                      )
                    }
                  />
                </label>
                <label className="field">
                  <span>Warranty</span>
                  <input
                    value={warranty}
                    onChange={(event) => setWarranty(event.target.value)}
                    placeholder="e.g. 12 tháng"
                  />
                </label>
              </div>
              <div className="row-actions">
                <button type="button" onClick={addToQuote}>
                  Add to quote
                </button>
              </div>
              <p className="source">
                Price and warranty come from HACOM POS and stay editable before adding.
              </p>
            </>
          )}
        </div>
      )}
    </WobblyBox>
  )
}
