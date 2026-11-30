import {
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  Pie,
  PieChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts'
import { useDashboard } from '../api/hooks'
import type { Status } from '../api/types'
import { ErrorBox, Loading } from '../components/QueryStates'
import { formatMonth, PRIORITY_COLOR, PRIORITY_LABEL, STATUS_COLOR, STATUS_LABEL } from '../labels'

const AXIS = { fontSize: 12, fill: '#5b6475' }

export function DashboardPage() {
  const { data: s, error, isPending } = useDashboard()
  if (isPending) return <Loading />
  if (error) return <ErrorBox error={error} />

  const statusData = (
    [
      ['Open', s.by_status.open],
      ['InProgress', s.by_status.in_progress],
      ['Done', s.by_status.done],
    ] as [Status, number][]
  ).map(([key, count]) => ({ key, label: STATUS_LABEL[key], count }))

  const priorityData = s.by_priority.map((p) => ({ ...p, label: PRIORITY_LABEL[p.key] }))
  const monthData = s.created_by_month.map((m) => ({ ...m, label: formatMonth(m.key) }))
  const pct = (n: number) => (s.total ? Math.round((n / s.total) * 100) : 0)

  return (
    <section>
      <div className="page-head">
        <div>
          <h1>Tableau de bord</h1>
          <p className="muted">Statistiques globales, identiques pour tous les utilisateurs.</p>
        </div>
      </div>

      <div className="stat-row">
        <div className="card stat">
          <div className="stat-label">Total</div>
          <div className="stat-value">{s.total}</div>
        </div>
        {statusData.map((d) => (
          <div className="card stat" key={d.key}>
            <div className="stat-label">
              <span className="legend-dot" style={{ background: STATUS_COLOR[d.key] }} />
              {d.label}
            </div>
            <div className="stat-value">
              {d.count} <span className="stat-pct">{pct(d.count)} %</span>
            </div>
          </div>
        ))}
      </div>

      <div className="grid-2">
        <div className="card chart-card">
          <h2 className="h2">Répartition par statut</h2>
          <ResponsiveContainer width="100%" height={240}>
            <PieChart>
              <Pie data={statusData} dataKey="count" nameKey="label" innerRadius={60} outerRadius={95} paddingAngle={2}>
                {statusData.map((d) => (
                  <Cell key={d.key} fill={STATUS_COLOR[d.key]} />
                ))}
              </Pie>
              <Tooltip />
            </PieChart>
          </ResponsiveContainer>
          <div className="legend">
            {statusData.map((d) => (
              <span key={d.key}>
                <span className="legend-dot" style={{ background: STATUS_COLOR[d.key] }} />
                {d.label} ({d.count})
              </span>
            ))}
          </div>
        </div>

        <div className="card chart-card">
          <h2 className="h2">Tickets par équipe</h2>
          <ResponsiveContainer width="100%" height={270}>
            <BarChart data={s.by_team} layout="vertical" margin={{ left: 20, right: 20 }}>
              <CartesianGrid horizontal={false} stroke="#eef0f4" />
              <XAxis type="number" allowDecimals={false} tick={AXIS} />
              <YAxis type="category" dataKey="team_name" width={170} tick={AXIS} />
              <Tooltip formatter={(v) => [v, 'Tickets']} />
              <Bar dataKey="count" fill="#2848c8" radius={[0, 4, 4, 0]} barSize={22} />
            </BarChart>
          </ResponsiveContainer>
        </div>

        <div className="card chart-card">
          <h2 className="h2">Tickets créés par mois</h2>
          <ResponsiveContainer width="100%" height={240}>
            <BarChart data={monthData}>
              <CartesianGrid vertical={false} stroke="#eef0f4" />
              <XAxis dataKey="label" tick={AXIS} />
              <YAxis allowDecimals={false} tick={AXIS} />
              <Tooltip formatter={(v) => [v, 'Tickets créés']} />
              <Bar dataKey="count" fill="#2848c8" radius={[4, 4, 0, 0]} barSize={36} />
            </BarChart>
          </ResponsiveContainer>
        </div>

        <div className="card chart-card">
          <h2 className="h2">Par priorité</h2>
          <ResponsiveContainer width="100%" height={240}>
            <BarChart data={priorityData}>
              <CartesianGrid vertical={false} stroke="#eef0f4" />
              <XAxis dataKey="label" tick={AXIS} />
              <YAxis allowDecimals={false} tick={AXIS} />
              <Tooltip formatter={(v) => [v, 'Tickets']} />
              <Bar dataKey="count" radius={[4, 4, 0, 0]} barSize={36}>
                {priorityData.map((p) => (
                  <Cell key={p.key} fill={PRIORITY_COLOR[p.key]} />
                ))}
              </Bar>
            </BarChart>
          </ResponsiveContainer>
        </div>
      </div>

      <div className="grid-2">
        <div className="card">
          <h2 className="h2">Par service</h2>
          {s.by_service.map((x) => (
            <div className="bar-row" key={x.key}>
              <span className="bar-label">{x.key}</span>
              <div className="bar-track">
                <div className="bar-fill" style={{ width: `${pct(x.count)}%` }} />
              </div>
              <span className="bar-value">{x.count}</span>
            </div>
          ))}
        </div>
        <div className="card">
          <h2 className="h2">Activité des agents</h2>
          <table className="table compact">
            <thead>
              <tr>
                <th>Agent</th>
                <th>Équipe</th>
                <th className="num">Tickets créés</th>
              </tr>
            </thead>
            <tbody>
              {s.agent_activity.map((a) => (
                <tr key={a.user_id}>
                  <td>{a.full_name}</td>
                  <td className="muted">{a.team_name}</td>
                  <td className="num">{a.tickets_created}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  )
}
