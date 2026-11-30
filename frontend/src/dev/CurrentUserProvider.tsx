import { useCallback, useState, type ReactNode } from 'react'
import { getCurrentUserId, setCurrentUserId } from './currentUser'
import { CurrentUserContext } from './currentUserContext'

export function CurrentUserProvider({ children }: { children: ReactNode }) {
  const [userId, setUserIdState] = useState<string | null>(getCurrentUserId)

  const setUserId = useCallback((id: string) => {
    setCurrentUserId(id)
    setUserIdState(id)
  }, [])

  return <CurrentUserContext value={{ userId, setUserId }}>{children}</CurrentUserContext>
}
