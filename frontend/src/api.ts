import type {
  DocumentFile,
  InventoryLookup,
  ProductMatch,
  Quote,
} from './types'

// Empty in local dev (Vite proxies /api to the backend); set to the backend
// URL (e.g. https://ragchatbot.onrender.com) in the deployed frontend.
const apiBase = import.meta.env.VITE_API_BASE_URL ?? ''

const apiUrl = (path: string) => `${apiBase}${path}`

async function request<T>(url: string, body: unknown): Promise<T> {
  const response = await fetch(apiUrl(url), {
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

export async function renderDocuments(payload: DocumentRequest): Promise<DocumentFile[]> {
  // The backend returns relative file paths; make them absolute so previews
  // and downloads also work when the frontend is hosted on another origin.
  const files = await request<DocumentFile[]>('/api/documents', payload)
  return files.map((file) => ({
    ...file,
    url: apiUrl(file.url),
    pdf_url: file.pdf_url && apiUrl(file.pdf_url),
  }))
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
    apiUrl(`/api/inventory/lookup?sku=${encodeURIComponent(sku)}`),
    token ? { headers: { authorization: `Bearer ${token}` } } : undefined,
  )
  if (!response.ok) {
    throw new Error((await response.text()) || response.statusText)
  }
  return (await response.json()) as InventoryLookup
}
