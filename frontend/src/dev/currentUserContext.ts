import { createContext, useContext } from 'react'

export interface CurrentUserContextValue {
  userId: string | null
  setUserId: (id: string) => void
}

export const CurrentUserContext = createContext<CurrentUserContextValue | null>(null)

export function useCurrentUserId(): CurrentUserContextValue {
  const ctx = useContext(CurrentUserContext)
  if (!ctx) throw new Error('useCurrentUserId must be used inside CurrentUserProvider')
  return ctx
}
