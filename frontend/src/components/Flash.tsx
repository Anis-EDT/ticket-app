import { useEffect } from 'react'
import { useLocation, useNavigate } from 'react-router'

/**
 * Success message passed through navigation: navigate(to, { state: { flash: '…' } }).
 * Cleared after a few seconds (and from history, so a reload doesn't show it again).
 */
export function Flash() {
  const location = useLocation()
  const navigate = useNavigate()
  const flash = (location.state as { flash?: string } | null)?.flash

  useEffect(() => {
    if (!flash) return
    const timer = setTimeout(
      () => navigate(location.pathname + location.search, { replace: true, state: null }),
      4000,
    )
    return () => clearTimeout(timer)
  }, [flash, location.pathname, location.search, navigate])

  if (!flash) return null
  return (
    <div className="flash" role="status">
      ✓ {flash}
    </div>
  )
}
