/**
 * Small deterministic PRNG (mulberry32). All demo data is generated from fixed
 * seeds so every run, screenshot and test sees the same values.
 */
export interface Rng {
  next(): number
  int(min: number, max: number): number
  float(min: number, max: number, decimals?: number): number
  pick<T>(items: readonly T[]): T
  bool(probability?: number): boolean
  shuffle<T>(items: readonly T[]): T[]
}

export function createRng(seed: number): Rng {
  let state = seed >>> 0
  const next = () => {
    state = (state + 0x6d2b79f5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const rng: Rng = {
    next,
    int: (min, max) => Math.floor(next() * (max - min + 1)) + min,
    float: (min, max, decimals = 2) => Number((next() * (max - min) + min).toFixed(decimals)),
    pick: (items) => {
      if (!items.length) throw new Error('pick() from empty list')
      return items[Math.floor(next() * items.length)] as never
    },
    bool: (probability = 0.5) => next() < probability,
    shuffle: (items) => {
      const copy = [...items]
      for (let i = copy.length - 1; i > 0; i--) {
        const j = Math.floor(next() * (i + 1))
        ;[copy[i], copy[j]] = [copy[j] as never, copy[i] as never]
      }
      return copy
    },
  }
  return rng
}

/** Stable 32-bit hash of a string, for deriving per-item seeds. */
export function hashString(value: string): number {
  let h = 2166136261
  for (let i = 0; i < value.length; i++) {
    h ^= value.charCodeAt(i)
    h = Math.imul(h, 16777619)
  }
  return h >>> 0
}
