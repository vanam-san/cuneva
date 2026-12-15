import { createRng } from '@/lib/random'

export type MediaTag = 'nature' | 'city' | 'abstract' | 'people'
export const MEDIA_TAGS: MediaTag[] = ['nature', 'city', 'abstract', 'people']

export interface MediaItem {
  id: string
  title: string
  kind: 'image' | 'video'
  tag: MediaTag
  width: number
  height: number
  /** ISO date */
  taken: string
  size: number
  src: string
}

const HUES: Record<MediaTag, [number, number]> = { nature: [90, 160], city: [200, 250], abstract: [280, 340], people: [15, 45] }
const NAMES: Record<MediaTag, string[]> = {
  nature: ['Forest trail', 'Alpine lake', 'Meadow', 'Coastline', 'Sunrise ridge'],
  city: ['Night skyline', 'Old town', 'Harbour', 'Rooftops', 'Metro station'],
  abstract: ['Waves', 'Gradient study', 'Shapes', 'Prism', 'Orbit'],
  people: ['Team offsite', 'Portrait', 'Market day', 'Concert', 'Workshop'],
}

/** Procedural SVG artwork so the gallery needs no network or bundled photos. */
function artwork(seed: number, tag: MediaTag, w: number, h: number): string {
  const rng = createRng(seed)
  const [h1, h2] = HUES[tag]
  const a = rng.int(h1, h2)
  const b = (a + rng.int(30, 90)) % 360
  const shapes = Array.from({ length: 6 }, () => {
    const r = rng.int(Math.min(w, h) / 10, Math.min(w, h) / 2.5)
    return `<circle cx="${rng.int(0, w)}" cy="${rng.int(0, h)}" r="${r}" fill="hsl(${rng.int(h1, h2)} 70% ${rng.int(45, 75)}%)" opacity="${rng.float(0.25, 0.6)}"/>`
  }).join('')
  const ground = tag === 'nature' || tag === 'city' ? `<path d="M0 ${h * 0.7} Q ${w / 3} ${h * 0.55} ${w / 2} ${h * 0.68} T ${w} ${h * 0.6} V ${h} H 0 Z" fill="hsl(${b} 40% 25%)" opacity="0.7"/>` : ''
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${a} 70% 60%)"/><stop offset="1" stop-color="hsl(${b} 65% 35%)"/></linearGradient></defs><rect width="${w}" height="${h}" fill="url(#g)"/>${shapes}${ground}</svg>`
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
}

export function demoMedia(): MediaItem[] {
  const rng = createRng(555)
  return Array.from({ length: 24 }, (_, i) => {
    const tag = MEDIA_TAGS[i % MEDIA_TAGS.length]!
    const [width, height] = rng.pick([[1200, 800], [800, 1200], [1000, 1000], [1600, 900]] as const)
    const kind = i === 5 || i === 14 ? 'video' : 'image'
    return {
      id: `m${i + 1}`,
      title: rng.pick(NAMES[tag]),
      kind,
      tag,
      width,
      height,
      taken: new Date(Date.UTC(2026, rng.int(0, 10), rng.int(1, 28))).toISOString().slice(0, 10),
      size: kind === 'video' ? rng.int(20, 90) * 1_048_576 : rng.int(800, 6000) * 1024,
      src: artwork(1000 + i, tag, width, height),
    }
  })
}
