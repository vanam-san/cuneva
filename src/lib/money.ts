/**
 * Money helpers matching `src-tauri/src/money.rs`.
 *
 * Amounts are integer **minor units** (paise, cents) held in a JS number. The backend caps them
 * at ±(2^53 − 1), so they are always exact here. Nothing in this module uses floating-point
 * arithmetic on money: parsing and formatting work on the digits, and conversion uses BigInt.
 * Locale formatting (₹1,23,456.78) belongs to the UI layer (Phase 7).
 */

/** Largest magnitude in minor units, the same bound the Rust `Money` type enforces. */
export const MAX_MINOR = Number.MAX_SAFE_INTEGER

export function isMinor(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value)
}

/** Parse a plain decimal such as `-1234.5` into minor units for a currency with `decimals` places. */
export function parseMinor(text: string, decimals: number): number {
  if (!Number.isInteger(decimals) || decimals < 0 || decimals > 4) throw new Error(`unsupported decimal places: ${decimals}`)
  const match = /^([+-]?)(\d*)(?:\.(\d*))?$/.exec(text.trim())
  const [, sign = '', whole = '', fraction = ''] = match ?? []
  if (!match || (whole === '' && fraction === '')) throw new Error(`“${text}” is not a valid amount`)
  if (fraction.length > decimals) throw new Error(`“${text}” has more than ${decimals} decimal place(s)`)
  const digits = (whole || '0') + fraction.padEnd(decimals, '0')
  const minor = BigInt(digits) * (sign === '-' ? BigInt(-1) : BigInt(1))
  if (minor > BigInt(MAX_MINOR) || minor < BigInt(-MAX_MINOR)) throw new Error(`“${text}” is outside the supported range`)
  return Number(minor)
}

/** Plain decimal text with exactly `decimals` places, for example `-1234.50`. */
export function formatMinor(minor: number, decimals: number): string {
  if (!isMinor(minor)) throw new Error(`${minor} is not an amount in minor units`)
  const sign = minor < 0 ? '-' : ''
  const digits = Math.abs(minor).toString().padStart(decimals + 1, '0')
  if (decimals === 0) return sign + digits
  return `${sign}${digits.slice(0, -decimals)}.${digits.slice(-decimals)}`
}

/** Check an exchange-rate string the way the backend does and return its canonical form. */
export function normalizeRate(text: string): string {
  const match = /^(\d*)(?:\.(\d*))?$/.exec(text.trim())
  const [, rawWhole = '', rawFraction = ''] = match ?? []
  if (!match || (rawWhole === '' && rawFraction === '')) throw new Error(`“${text}” is not a valid exchange rate`)
  const whole = rawWhole.replace(/^0+/, '')
  const fraction = rawFraction.replace(/0+$/, '')
  if (fraction.length > 12) throw new Error('an exchange rate can have at most 12 decimal places')
  const significant = (whole + fraction).replace(/^0+/, '')
  if (!significant) throw new Error('an exchange rate must be greater than zero')
  if (significant.length > 18) throw new Error('an exchange rate can have at most 18 significant digits')
  return fraction ? `${whole || '0'}.${fraction}` : whole
}

/**
 * Convert `minor` (a currency with `fromDecimals` places) at `rate` into minor units of a
 * currency with `toDecimals` places, rounding half to even. Example: $50.00 → ₹4,160.00 at 83.20.
 */
export function convertMinor(minor: number, fromDecimals: number, toDecimals: number, rate: string): number {
  if (!isMinor(minor)) throw new Error(`${minor} is not an amount in minor units`)
  const canonical = normalizeRate(rate)
  const [whole = '0', fraction = ''] = canonical.split('.')
  const ten = BigInt(10)
  let num = BigInt(minor) * BigInt(whole + fraction)
  let den = ten ** BigInt(fraction.length)
  if (toDecimals > fromDecimals) num *= ten ** BigInt(toDecimals - fromDecimals)
  else den *= ten ** BigInt(fromDecimals - toDecimals)
  const result = divRoundHalfEven(num, den)
  if (result > BigInt(MAX_MINOR) || result < BigInt(-MAX_MINOR)) throw new Error('amount is outside the supported range')
  return Number(result)
}

function divRoundHalfEven(num: bigint, den: bigint): bigint {
  const zero = BigInt(0)
  const quotient = num / den // truncates toward zero
  const remainder = num % den
  if (remainder === zero) return quotient
  const away = num < zero ? BigInt(-1) : BigInt(1)
  const twice = (remainder < zero ? -remainder : remainder) * BigInt(2)
  if (twice < den) return quotient
  if (twice > den) return quotient + away
  return quotient % BigInt(2) === zero ? quotient : quotient + away
}

/** Most decimal places and significant digits a rate keeps (as `src-tauri/src/money.rs`). */
const MAX_RATE_DECIMALS = 12
const MAX_RATE_DIGITS = 18

/**
 * `a / b` for two rates, rounded half-even to 12 decimal places (fewer when the whole part is
 * long), exactly like `Rate::divide` in Rust. Used for cross and inverse rates.
 */
export function divideRate(a: string, b: string): string {
  const [aw = '0', af = ''] = normalizeRate(a).split('.')
  const [bw = '0', bf = ''] = normalizeRate(b).split('.')
  const ten = BigInt(10)
  const zero = BigInt(0)
  const num = BigInt(aw + af) * ten ** BigInt(bf.length)
  const den = BigInt(bw + bf) * ten ** BigInt(af.length)
  const whole = num / den
  const wholeDigits = whole === zero ? 0 : whole.toString().length
  if (wholeDigits > MAX_RATE_DIGITS) throw new Error('the exchange rate is too large')
  const places = Math.min(MAX_RATE_DECIMALS, MAX_RATE_DIGITS - wholeDigits)
  let digits = whole
  let rem = num % den
  for (let i = 0; i < places; i++) {
    rem *= ten
    digits = digits * ten + rem / den
    rem %= den
  }
  const twice = rem * BigInt(2)
  if (twice > den || (twice === den && digits % BigInt(2) === BigInt(1))) digits += BigInt(1)
  if (digits === zero) throw new Error('the exchange rate is too small to keep')
  const text = digits.toString().padStart(places + 1, '0')
  return normalizeRate(places ? `${text.slice(0, -places)}.${text.slice(-places)}` : text)
}

/** Group the digits of a whole number: Indian style (12,34,567) or international (1,234,567). */
export function groupDigits(whole: string, style: 'indian' | 'international'): string {
  if (whole.length <= 3) return whole
  const last3 = whole.slice(-3)
  const rest = whole.slice(0, -3)
  const size = style === 'indian' ? 2 : 3
  const groups: string[] = []
  for (let end = rest.length; end > 0; end -= size) groups.unshift(rest.slice(Math.max(0, end - size), end))
  return `${groups.join(',')},${last3}`
}

/**
 * Money in minor units as text with Indian digit grouping, for INR (D24): ₹1,23,456.78 and
 * −₹500.00. Built from the digits of `formatMinor`; no floating-point value is involved.
 */
export function formatIndian(minor: number, decimals: number, symbol = '₹', sign: 'auto' | 'always' | 'exceptZero' = 'auto'): string {
  const text = formatMinor(minor, decimals)
  const negative = text.startsWith('-')
  const [whole = '0', fraction] = (negative ? text.slice(1) : text).split('.')
  const body = `${symbol}${groupDigits(whole, 'indian')}${fraction ? `.${fraction}` : ''}`
  if (negative) return `-${body}`
  if (sign === 'always' || (sign === 'exceptZero' && minor !== 0)) return `+${body}`
  return body
}

/**
 * A short amount for chart axes in Indian units: ₹950, ₹12.5K, ₹1.2L (lakh), ₹3.4Cr (crore).
 * Labels only: rounded for display, never stored.
 */
export function compactIndian(minor: number, decimals: number, symbol = '₹'): string {
  const whole = Math.trunc(Math.abs(minor) / 10 ** decimals)
  const sign = minor < 0 ? '-' : ''
  const units: [number, string][] = [
    [1e7, 'Cr'],
    [1e5, 'L'],
    [1e3, 'K'],
  ]
  for (const [size, suffix] of units) {
    if (whole >= size) {
      const value = Math.round((whole / size) * 10) / 10
      return `${sign}${symbol}${Number.isInteger(value) ? value : value.toFixed(1)}${suffix}`
    }
  }
  return `${sign}${symbol}${whole}`
}
