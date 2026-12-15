export interface Place {
  id: string
  name: string
  city: string
  category: 'office' | 'warehouse' | 'store'
  lat: number
  lng: number
}

/** Public city-centre coordinates used as sample locations. */
export const PLACES: Place[] = [
  { id: 'p1', name: 'HQ', city: 'Berlin', category: 'office', lat: 52.52, lng: 13.405 },
  { id: 'p2', name: 'Design studio', city: 'Lisbon', category: 'office', lat: 38.7223, lng: -9.1393 },
  { id: 'p3', name: 'Engineering hub', city: 'Bengaluru', category: 'office', lat: 12.9716, lng: 77.5946 },
  { id: 'p4', name: 'East coast store', city: 'New York', category: 'store', lat: 40.7128, lng: -74.006 },
  { id: 'p5', name: 'Pacific store', city: 'Tokyo', category: 'store', lat: 35.6762, lng: 139.6503 },
  { id: 'p6', name: 'Distribution centre', city: 'Rotterdam', category: 'warehouse', lat: 51.9244, lng: 4.4777 },
  { id: 'p7', name: 'Southern warehouse', city: 'São Paulo', category: 'warehouse', lat: -23.5505, lng: -46.6333 },
  { id: 'p8', name: 'Oceania store', city: 'Sydney', category: 'store', lat: -33.8688, lng: 151.2093 },
]
