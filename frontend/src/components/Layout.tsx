import { NavLink, Outlet } from 'react-router'
import { useMe } from '../api/hooks'
import { useCurrentUserId } from '../dev/currentUserContext'
import { UserSwitcher } from '../dev/UserSwitcher'
import { ROLE_LABEL } from '../labels'
import { Loading } from './QueryStates'

function CurrentUserCard() {
  const { data: me } = useMe()
  if (!me) return null
  const initials = `${me.first_name[0]}${me.last_name[0]}`
  return (
    <div className="me-card">
      <div className="avatar" aria-hidden>
        {initials}
      </div>
      <div>
        <div className="me-name">{me.full_name}</div>
        <div className="me-meta">
          {me.business_role} · {ROLE_LABEL[me.app_role]} · {me.team.name}
        </div>
      </div>
    </div>
  )
}

export function Layout() {
  const { userId } = useCurrentUserId()

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <span className="logo" aria-hidden />
          Tickets
        </div>
        <nav className="nav">
          <NavLink to="/" end>
            Tableau de bord
          </NavLink>
          <NavLink to="/tickets">Tickets</NavLink>
          <NavLink to="/equipe">Mon équipe</NavLink>
        </nav>
        <div className="topbar-right">
          <UserSwitcher />
          {userId && <CurrentUserCard />}
        </div>
      </header>
      <main className="content">{userId ? <Outlet /> : <Loading label="Chargement des utilisateurs…" />}</main>
    </div>
  )
}
