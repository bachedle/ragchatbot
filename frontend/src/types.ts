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

export type QuoteLine = {
  product_name: string
  sku: string | null
  quantity: number
  unit_price: number
  discount_percent: number | null
  warranty: string | null
  max_quantity: number | null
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

export type InventoryItem = {
  sku: string
  product_name: string
  unit: string
  price: number
  warranty: string | null
  on_hand: number
  warehouse_code: string | null
  warehouse_name: string | null
}

export type InventoryLookup = {
  sku: string
  item: InventoryItem | null
}
