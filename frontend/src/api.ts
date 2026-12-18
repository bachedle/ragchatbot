import type {
  DocumentFile,
  InventoryLookup,
  ProductMatch,
  Quote,
} from './types'

async function request<T>(url: string, body: unknown): Promise<T> {
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  if (!response.ok) {
    throw new Error((await response.text()) || response.statusText)
  }
  return (await response.json()) as T
}

export function findProducts(query: string): Promise<ProductMatch[]> {
  return request<ProductMatch[]>('/api/find_product', { query })
}

export type DocumentRequest = {
  fields: Record<string, string>
  quote: Quote
  include_pdf: boolean
}

export function renderDocuments(payload: DocumentRequest): Promise<DocumentFile[]> {
  return request<DocumentFile[]>('/api/documents', payload)
}

export type PreviewEntry = {
  url?: string
  content?: string
}

export async function lookupInventory(
  sku: string,
  token?: string,
): Promise<InventoryLookup> {
  const response = await fetch(
    `/api/inventory/lookup?sku=${encodeURIComponent(sku)}`,
    token ? { headers: { authorization: `Bearer ${token}` } } : undefined,
  )
  if (!response.ok) {
    throw new Error((await response.text()) || response.statusText)
  }
  return (await response.json()) as InventoryLookup
}
