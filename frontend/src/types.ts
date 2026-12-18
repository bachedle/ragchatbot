export type SourceDoc = {
  file_or_url: string
  locator: string
  snippet: string
}

export type ProductMatch = {
  sku: string
  product_name: string
  source_doc: SourceDoc
}

export type DocumentFile = {
  name: string
  url: string
  pdf_url: string | null
}

export type ProductPreview = {
  status: 'fetched' | 'pasted' | 'failed'
  product_name: string
  unit_price: number | null
  quantity: number
  warranty: string
  product_link: string | null
  message: string
}

export type QuoteLine = {
  product_name: string
  product_link: string | null
  quantity: number
  unit_price: number
  discount_percent: number | null
  warranty: string | null
}

export type Customer = {
  company_name: string
  address: string
  tax_id: string
  representative: string
  position: string
  delivery_address: string | null
  receiver: string | null
  receiver_phone: string | null
}

export type Quote = {
  customer: Customer
  lines: QuoteLine[]
}
