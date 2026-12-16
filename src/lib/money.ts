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
