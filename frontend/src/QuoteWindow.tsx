import { useState, type FormEvent } from 'react'
import { renderDocuments } from './api'
import { DocumentPreviews } from './DocumentPreviews'
import { InventoryPanel } from './InventoryPanel'
import { formatVnd, lineTotal, quoteTotal } from './quote'
import { WobblyBox } from './WobblyBox'
import type { DocumentFile, QuoteLine } from './types'

type Props = {
  lines: QuoteLine[]
  onChangeLines: (lines: QuoteLine[]) => void
}

type DocumentFields = {
  NGAYTAO: string
  NAM: string
  TENCONGTY_KHACH: string
  TENNV_NV: string
  SDT_NV: string
  TONGGIA_TEXT: string
}

type CustomerForm = {
  company_name: string
  address: string
  tax_id: string
  representative: string
  position: string
  delivery_address: string
  receiver: string
  receiver_phone: string
}

function defaultFields(): DocumentFields {
  const now = new Date()
  return {
    NGAYTAO: `${String(now.getDate()).padStart(2, '0')}${String(now.getMonth() + 1).padStart(2, '0')}`,
    NAM: String(now.getFullYear()),
    TENCONGTY_KHACH: '',
    TENNV_NV: '',
    SDT_NV: '',
    TONGGIA_TEXT: '',
  }
}

const emptyCustomer: CustomerForm = {
  company_name: '',
  address: '',
  tax_id: '',
  representative: '',
  position: '',
  delivery_address: '',
  receiver: '',
  receiver_phone: '',
}

export function QuoteWindow({ lines, onChangeLines }: Props) {
  const [fields, setFields] = useState<DocumentFields>(defaultFields)
  const [customer, setCustomer] = useState<CustomerForm>(emptyCustomer)
  const [includePdf, setIncludePdf] = useState(true)
  const [files, setFiles] = useState<DocumentFile[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const total = quoteTotal(lines)

  function updateLine(index: number, patch: Partial<QuoteLine>) {
    onChangeLines(
      lines.map((line, position) => (position === index ? { ...line, ...patch } : line)),
    )
  }

  function removeLine(index: number) {
    onChangeLines(lines.filter((_, position) => position !== index))
  }

  function addLine() {
    onChangeLines([
      ...lines,
      {
        product_name: '',
        sku: null,
        quantity: 1,
        unit_price: 0,
        discount_percent: null,
        warranty: null,
        max_quantity: null,
      },
    ])
  }

  function addInventoryLine(line: QuoteLine) {
    const existing = lines.findIndex(
      (current) =>
        current.sku &&
        line.sku &&
        current.sku.toUpperCase() === line.sku.toUpperCase(),
    )
    if (existing < 0) {
      onChangeLines([...lines, line])
      return
    }
    onChangeLines(
      lines.map((current, index) => {
        if (index !== existing) {
          return current
        }
        const max = current.max_quantity ?? line.max_quantity
        return {
          ...current,
          quantity: Math.min(max ?? Infinity, current.quantity + line.quantity),
          unit_price: line.unit_price,
          warranty: line.warranty,
          max_quantity: max,
        }
      }),
    )
  }

  function updateField<K extends keyof DocumentFields>(key: K, value: DocumentFields[K]) {
    setFields((current) => ({ ...current, [key]: value }))
  }

  function updateCustomer<K extends keyof CustomerForm>(key: K, value: string) {
    setCustomer((current) => ({ ...current, [key]: value }))
  }

  async function generate(event: FormEvent) {
    event.preventDefault()
    setBusy(true)
    setError('')
    try {
      const rendered = await renderDocuments({
        fields: { ...fields },
        quote: {
          customer: {
            ...customer,
            delivery_address: customer.delivery_address.trim() || null,
            receiver: customer.receiver.trim() || null,
            receiver_phone: customer.receiver_phone.trim() || null,
          },
          lines,
        },
        include_pdf: includePdf,
      })
      setFiles(rendered)
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Could not render documents')
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="panel-stack">
      <InventoryPanel onAdd={addInventoryLine} />

      <WobblyBox className="panel">
        <div className="panel-head">
          <h2 className="panel-title">Quote lines</h2>
          <button type="button" className="ghost" onClick={addLine}>
            Add line
          </button>
        </div>
        {lines.length === 0 ? (
          <p className="empty">
            Add a line here, look up a SKU, or pick a product in the Find tab.
          </p>
        ) : (
          <table className="lines">
            <thead>
              <tr>
                <th>Product</th>
                <th>Qty</th>
                <th>Unit price (VND)</th>
                <th>Discount %</th>
                <th>Warranty</th>
                <th>Line total</th>
                <th>
                  <span className="sr-only">Remove</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {lines.map((line, index) => (
                <tr key={index}>
                  <td data-label="Product">
                    <div className="line-product">
                      <input
                        aria-label={`Product name for line ${index + 1}`}
                        value={line.product_name}
                        placeholder="Product name"
                        onChange={(event) =>
                          updateLine(index, { product_name: event.target.value })
                        }
                      />
                      <input
                        aria-label={`SKU for line ${index + 1}`}
                        value={line.sku ?? ''}
                        placeholder="SKU"
                        onChange={(event) =>
                          updateLine(index, {
                            sku: event.target.value || null,
                            max_quantity: null,
                          })
                        }
                      />
                    </div>
                  </td>
                  <td data-label="Qty">
                    <input
                      aria-label={`Quantity for ${line.product_name}`}
                      type="number"
                      min={1}
                      max={line.max_quantity ?? undefined}
                      value={line.quantity}
                      onChange={(event) => {
                        const next = Math.max(1, Number(event.target.value))
                        updateLine(index, {
                          quantity:
                            line.max_quantity === null
                              ? next
                              : Math.min(line.max_quantity, next),
                        })
                      }}
                    />
                    {line.max_quantity !== null && (
                      <span className="sku-line">Max {line.max_quantity}</span>
                    )}
                  </td>
                  <td data-label="Unit price">
                    <input
                      aria-label={`Unit price for ${line.product_name}`}
                      type="number"
                      min={0}
                      value={line.unit_price}
                      onChange={(event) =>
                        updateLine(index, {
                          unit_price: Math.max(0, Number(event.target.value)),
                        })
                      }
                    />
                  </td>
                  <td data-label="Discount %">
                    <input
                      aria-label={`Discount percent for ${line.product_name}`}
                      type="number"
                      min={0}
                      max={100}
                      value={line.discount_percent ?? ''}
                      onChange={(event) =>
                        updateLine(index, {
                          discount_percent:
                            event.target.value === ''
                              ? null
                              : Math.min(100, Math.max(0, Number(event.target.value))),
                        })
                      }
                    />
                  </td>
                  <td data-label="Warranty">
                    <input
                      aria-label={`Warranty for ${line.product_name}`}
                      value={line.warranty ?? ''}
                      placeholder="Warranty"
                      onChange={(event) =>
                        updateLine(index, { warranty: event.target.value || null })
                      }
                    />
                  </td>
                  <td data-label="Line total" className="line-total">
                    {formatVnd(lineTotal(line))}
                  </td>
                  <td data-label="">
                    <button
                      type="button"
                      className="ghost small"
                      onClick={() => removeLine(index)}
                      aria-label={`Remove ${line.product_name}`}
                    >
                      Remove
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td colSpan={5} className="total-label">
                  Total
                </td>
                <td className="line-total">{formatVnd(total)}</td>
                <td />
              </tr>
            </tfoot>
          </table>
        )}
      </WobblyBox>

      <form onSubmit={generate} className="panel-stack">
        <WobblyBox className="panel">
          <h2 className="panel-title">Customer</h2>
          <div className="field-grid">
            <label className="field">
              <span>Company name</span>
              <input
                value={customer.company_name}
                onChange={(event) => updateCustomer('company_name', event.target.value)}
              />
            </label>
            <label className="field">
              <span>Address</span>
              <input
                value={customer.address}
                onChange={(event) => updateCustomer('address', event.target.value)}
              />
            </label>
            <label className="field">
              <span>Tax ID</span>
              <input
                value={customer.tax_id}
                onChange={(event) => updateCustomer('tax_id', event.target.value)}
              />
            </label>
            <label className="field">
              <span>Representative</span>
              <input
                value={customer.representative}
                onChange={(event) => updateCustomer('representative', event.target.value)}
              />
            </label>
            <label className="field">
              <span>Position</span>
              <input
                value={customer.position}
                onChange={(event) => updateCustomer('position', event.target.value)}
              />
            </label>
            <label className="field">
              <span>Delivery address</span>
              <input
                value={customer.delivery_address}
                onChange={(event) => updateCustomer('delivery_address', event.target.value)}
              />
            </label>
            <label className="field">
              <span>Receiver</span>
              <input
                value={customer.receiver}
                onChange={(event) => updateCustomer('receiver', event.target.value)}
              />
            </label>
            <label className="field">
              <span>Receiver phone</span>
              <input
                value={customer.receiver_phone}
                onChange={(event) => updateCustomer('receiver_phone', event.target.value)}
              />
            </label>
          </div>
        </WobblyBox>

        <WobblyBox className="panel">
          <h2 className="panel-title">Document fields</h2>
          <div className="field-grid">
            <label className="field">
              <span>Creation date (DDMM)</span>
              <input
                value={fields.NGAYTAO}
                onChange={(event) => updateField('NGAYTAO', event.target.value)}
                maxLength={4}
                pattern="[0-9]{4}"
                required
              />
            </label>
            <label className="field">
              <span>Year</span>
              <input
                value={fields.NAM}
                onChange={(event) => updateField('NAM', event.target.value)}
                inputMode="numeric"
                required
              />
            </label>
            <label className="field">
              <span>Contract slug</span>
              <input
                value={fields.TENCONGTY_KHACH}
                onChange={(event) => updateField('TENCONGTY_KHACH', event.target.value)}
                required
              />
            </label>
            <label className="field">
              <span>Seller name</span>
              <input
                value={fields.TENNV_NV}
                onChange={(event) => updateField('TENNV_NV', event.target.value)}
                required
              />
            </label>
            <label className="field">
              <span>Seller phone</span>
              <input
                value={fields.SDT_NV}
                onChange={(event) => updateField('SDT_NV', event.target.value)}
                required
              />
            </label>
            <label className="field">
              <span>Amount in words</span>
              <input
                value={fields.TONGGIA_TEXT}
                onChange={(event) => updateField('TONGGIA_TEXT', event.target.value)}
                placeholder="Mười bốn triệu bốn trăm nghìn đồng"
                required
              />
            </label>
          </div>
          <label className="check">
            <input
              type="checkbox"
              checked={includePdf}
              onChange={(event) => setIncludePdf(event.target.checked)}
            />
            Include PDF previews
          </label>
          <button type="submit" disabled={busy || lines.length === 0}>
            {busy ? 'Generating...' : 'Generate documents'}
          </button>
          {error && (
            <p className="alert" role="alert">
              {error}
            </p>
          )}
        </WobblyBox>
      </form>

      <DocumentPreviews files={files} />
    </div>
  )
}
