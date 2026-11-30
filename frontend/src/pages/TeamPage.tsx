import { useMe, useTeam, useTeamMembers } from '../api/hooks'
import { Empty, ErrorBox, Loading } from '../components/QueryStates'
import { formatDate, ROLE_LABEL } from '../labels'

export function TeamPage() {
  const { data: me } = useMe()
  const team = useTeam(me?.team.id)
  const members = useTeamMembers(me?.team.id)

  if (!me || team.isPending) return <Loading />
  if (team.error) return <ErrorBox error={team.error} />
  const t = team.data

  return (
    <section>
      <div className="page-head">
        <div>
          <h1>{t.name}</h1>
          <p className="muted">{t.description}</p>
        </div>
        {t.can_manage && (
          <button type="button" className="btn btn-primary" disabled title="Disponible en phase 2">
            + Ajouter un membre
          </button>
        )}
      </div>

      <div className="stat-row">
        <div className="card stat">
          <div className="stat-label">Admin d'équipe</div>
          <div className="stat-value small">{t.admin.full_name}</div>
        </div>
        <div className="card stat">
          <div className="stat-label">Membres</div>
          <div className="stat-value">{t.member_count}</div>
        </div>
        <div className="card stat">
          <div className="stat-label">Créée le</div>
          <div className="stat-value small">{formatDate(t.created_at)}</div>
        </div>
      </div>

      <h2 className="h2">Membres</h2>
      {members.isPending ? (
        <Loading />
      ) : members.error ? (
        <ErrorBox error={members.error} />
      ) : members.data.length === 0 ? (
        <Empty>Aucun membre.</Empty>
      ) : (
        <div className="card table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Nom</th>
                <th>Rôle métier</th>
                <th>Rôle applicatif</th>
                <th>Email</th>
                <th>Statut</th>
              </tr>
            </thead>
            <tbody>
              {members.data.map((m) => (
                <tr key={m.id} className={m.is_active ? '' : 'row-muted'}>
                  <td>
                    {m.full_name}
                    {m.id === me.id && <span className="you">vous</span>}
                  </td>
                  <td>{m.business_role}</td>
                  <td>
                    <span className={`badge role-${m.app_role}`}>{ROLE_LABEL[m.app_role]}</span>
                  </td>
                  <td className="muted">{m.email}</td>
                  <td>{m.is_active ? 'Actif' : 'Désactivé'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  )
}
