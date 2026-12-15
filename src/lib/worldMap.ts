import { registerMap } from 'echarts/core'
import type { Feature, FeatureCollection, Geometry, Position } from 'geojson'

let names: string[] = []
let loading: Promise<string[]> | undefined

/** Country names of the registered world map (empty until `ensureWorldMap` resolves). */
export function worldCountryNames(): string[] {
  return names
}

/**
 * Rings that straddle the antimeridian (e.g. Chukotka, Fiji) mix longitudes near
 * +180 and -180, which planar renderers draw as a band across the map. Shift the
 * western part east so the ring stays contiguous. Exported for tests.
 */
export function unwrapRing(ring: Position[]): Position[] {
  const crosses = ring.some(([lon]) => (lon ?? 0) > 160) && ring.some(([lon]) => (lon ?? 0) < -160)
  return crosses ? ring.map(([lon = 0, lat = 0]) => [lon < 0 ? lon + 360 : lon, lat]) : ring
}

function unwrapGeometry(geometry: Geometry): Geometry {
  if (geometry.type === 'Polygon') return { ...geometry, coordinates: geometry.coordinates.map(unwrapRing) }
  if (geometry.type === 'MultiPolygon') return { ...geometry, coordinates: geometry.coordinates.map((p) => p.map(unwrapRing)) }
  return geometry
}

/**
 * Lazily convert the bundled Natural Earth 1:110m TopoJSON (world-atlas, ISC)
 * to GeoJSON and register it with ECharts as `world`. No network access.
 * Antarctica is omitted: it distorts equirectangular choropleths.
 */
export function ensureWorldMap(): Promise<string[]> {
  loading ??= (async () => {
    const [{ feature }, topo] = await Promise.all([
      import('topojson-client'),
      import('world-atlas/countries-110m.json').then((m) => m.default),
    ])
    const topology = topo as unknown as Parameters<typeof feature>[0]
    const geo = feature(topology, topology.objects.countries as never) as unknown as FeatureCollection
    const features: Feature[] = geo.features
      .filter((f) => f.properties?.name !== 'Antarctica' && f.geometry)
      .map((f) => ({ ...f, geometry: unwrapGeometry(f.geometry) }))
    registerMap('world', { type: 'FeatureCollection', features } as never)
    names = features.map((f) => String(f.properties?.name ?? '')).filter(Boolean)
    return names
  })()
  return loading
}
