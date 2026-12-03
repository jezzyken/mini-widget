const CAP_MS = 7 * 24 * 60 * 60 * 1000

export function formatDuration(ms: number): string {
  const clamped = Math.min(Math.max(ms, 0), CAP_MS)
  const totalMinutes = Math.floor(clamped / 60000)
  const days = Math.floor(totalMinutes / 1440)
  const hours = Math.floor((totalMinutes - days * 1440) / 60)
  if (days > 0) return `${days}d ${hours}h`
  return `${hours}h ${totalMinutes % 60}m`
}
