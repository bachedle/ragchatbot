import { useState } from 'react'
import { FindWindow } from './FindWindow'
import { QuoteWindow } from './QuoteWindow'
import { formatVnd, quoteTotal } from './quote'
import type { ProductMatch, QuoteLine } from './types'

type Tab = 'find' | 'quote'

export default function App() {
  const [tab, setTab] = useState<Tab>('find')
  const [lines, setLines] = useState<QuoteLine[]>([])

  function addProduct(product: ProductMatch) {
    setLines((current) => {
      const existing = current.findIndex((line) => line.product_name === product.product_name)
      if (existing >= 0) {
        return current.map((line, index) =>
          index === existing ? { ...line, quantity: line.quantity + 1 } : line,
        )
      }
      return [
        ...current,
        {
          product_name: product.product_name,
          sku: product.sku,
          quantity: 1,
          unit_price: 0,
          discount_percent: null,
          warranty: null,
          max_quantity: null,
        },
      ]
    })
  }

  function selectTab(next: Tab) {
    setTab(next)
    window.scrollTo({ top: 0, behavior: 'instant' })
  }

  const total = quoteTotal(lines)

  return (
    <div className="app">
      <header className="masthead">
        <h1>HACOM Quote Desk</h1>
        <svg className="squiggle" viewBox="0 0 220 12" aria-hidden="true">
          <path
            d="M2 8 Q 28 2 55 7 T 110 7 T 165 6 T 218 8"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
          />
        </svg>
        <p className="tagline">Windows and Office quotes, straight off the notebook.</p>
      </header>

      <nav className="ribbon" role="tablist" aria-label="Workspace">
        <button
          id="tab-find"
          type="button"
          role="tab"
          aria-selected={tab === 'find'}
          aria-controls="panel-find"
          className={`ribbon-tab${tab === 'find' ? ' is-active' : ''}`}
          onClick={() => selectTab('find')}
        >
          Find
        </button>
        <button
          id="tab-quote"
          type="button"
          role="tab"
          aria-selected={tab === 'quote'}
          aria-controls="panel-quote"
          className={`ribbon-tab${tab === 'quote' ? ' is-active' : ''}`}
          onClick={() => selectTab('quote')}
        >
          Quote &amp; Documents
          {lines.length > 0 && <span className="tab-count">{lines.length}</span>}
        </button>
      </nav>

      <main>
        <div role="tabpanel" id="panel-find" aria-labelledby="tab-find" hidden={tab !== 'find'}>
          <FindWindow onAdd={addProduct} />
        </div>
        <div role="tabpanel" id="panel-quote" aria-labelledby="tab-quote" hidden={tab !== 'quote'}>
          <QuoteWindow lines={lines} onChangeLines={setLines} />
        </div>
      </main>

      <footer className="sticky-strip" aria-live="polite">
        <span>
          {lines.length} {lines.length === 1 ? 'line' : 'lines'}
        </span>
        <span>Total {formatVnd(total)} ₫</span>
      </footer>
    </div>
  )
}
