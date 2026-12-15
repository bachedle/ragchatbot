import { useState, type FormEvent } from 'react'
import { findProducts } from './api'
import { WobblyBox } from './WobblyBox'
import type { ProductMatch } from './types'

type Props = {
  onAdd: (product: ProductMatch) => void
}

export function FindWindow({ onAdd }: Props) {
  const [query, setQuery] = useState('')
  const [matches, setMatches] = useState<ProductMatch[]>([])
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [searched, setSearched] = useState(false)

  async function search(event: FormEvent) {
    event.preventDefault()
    const need = query.trim()
    if (!need) {
      return
    }
    setLoading(true)
    setError('')
    try {
      setMatches(await findProducts(need))
      setSearched(true)
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Lookup failed')
    } finally {
      setLoading(false)
    }
  }

  return (
    <section aria-label="Find products">
      <WobblyBox className="panel">
        <h2 className="panel-title">What does the customer need?</h2>
      <form className="need-form" onSubmit={search}>
        <label className="field">
          <span>Need, in Vietnamese or English</span>
          <textarea
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            rows={3}
            placeholder="e.g. văn phòng bản quyền cho sinh viên"
          />
        </label>
        <button type="submit" disabled={loading}>
          {loading ? 'Searching...' : 'Find products'}
        </button>
      </form>

      {error && (
        <p className="alert" role="alert">
          {error}
        </p>
      )}

      {searched && !loading && !error && matches.length === 0 && (
        <p className="empty">No matching products.</p>
      )}

      <div className="product-grid">
        {matches.map((match) => (
          <WobblyBox key={match.sku} className="product-card">
            <h3>{match.product_name}</h3>
            <p className="sku">{match.sku}</p>
            <p className="snippet">{match.source_doc.snippet}</p>
            <p className="source">
              {match.source_doc.file_or_url} · {match.source_doc.locator}
            </p>
            <button type="button" onClick={() => onAdd(match)}>
              Add to quote
            </button>
          </WobblyBox>
        ))}
      </div>
      </WobblyBox>
    </section>
  )
}
