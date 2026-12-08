export interface TaxPreviewBreakdown {
  subtotal: number;
  tax: number;
  total: number;
}

/**
 * Mirrors backend `calculate_fee_tax_breakdown` for live UI previews.
 */
export function calculateTaxPreview(
  amount: number,
  taxRate: number,
  isInclusive: boolean,
): TaxPreviewBreakdown {
  const safeAmount = Number.isFinite(amount) && amount > 0 ? amount : 0;
  const safeRate = Number.isFinite(taxRate) && taxRate > 0 ? taxRate : 0;
  if (safeRate <= 0 || safeAmount <= 0) {
    const rounded = Math.round(safeAmount * 100) / 100;
    return { subtotal: rounded, tax: 0, total: rounded };
  }
  if (isInclusive) {
    const total = Math.round(safeAmount * 100) / 100;
    const subtotal = Math.round((total / (1 + safeRate / 100)) * 100) / 100;
    const tax = Math.round((total - subtotal) * 100) / 100;
    return { subtotal, tax, total };
  }
  const subtotal = Math.round(safeAmount * 100) / 100;
  const tax = Math.round(((subtotal * safeRate) / 100) * 100) / 100;
  const total = Math.round((subtotal + tax) * 100) / 100;
  return { subtotal, tax, total };
}
