import { useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { useDevUsers } from '../api/hooks'
import { ROLE_LABEL } from '../labels'
import { useCurrentUserId } from './currentUserContext'

/** DEV ONLY: impersonate any fixture user. Removed with real auth (phase 3). */
export function UserSwitcher() {
  const { userId, setUserId } = useCurrentUserId()
  const { data: users } = useDevUsers()
  const queryClient = useQueryClient()

  // First visit (or stale id): default to the first active user.
  useEffect(() => {
    if (!users?.length) return
    const current = users.find((u) => u.id === userId)
    if (!current || !current.is_active) {
      const first = users.find((u) => u.is_active)
      if (first) setUserId(first.id)
    }
  }, [users, userId, setUserId])

  if (!users) return null

  const teams = [...new Set(users.map((u) => u.team.name))]

  return (
    <label className="dev-switcher" title="Outil de développement : simule l'utilisateur connecté">
      <span className="dev-pill">DEV</span>
      <select
        value={userId ?? ''}
        onChange={(e) => {
          setUserId(e.target.value)
          queryClient.removeQueries({ predicate: (q) => q.queryKey[0] !== 'dev-users' })
        }}
      >
        {teams.map((team) => (
          <optgroup key={team} label={team}>
            {users
              .filter((u) => u.team.name === team)
              .map((u) => (
                <option key={u.id} value={u.id} disabled={!u.is_active}>
                  {u.full_name} · {ROLE_LABEL[u.app_role]}
                  {u.is_active ? '' : ' (désactivé)'}
                </option>
              ))}
          </optgroup>
        ))}
      </select>
    </label>
  )
}
