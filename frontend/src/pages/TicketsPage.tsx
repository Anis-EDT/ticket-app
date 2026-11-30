import { Link, useSearchParams } from 'react-router'
import { useTeamMembers, useMe, useTickets } from '../api/hooks'
import type { Priority, Service, SortField, SortOrder, Status, TicketListQuery } from '../api/types'
import { PriorityBadge, ServiceTag, StatusBadge } from '../components/Badges'
import { Flash } from '../components/Flash'
import { Empty, ErrorBox, Loading } from '../components/QueryStates'
import {
  formatDate,
  PRIORITIES,
  PRIORITY_LABEL,
  SERVICES,
  SORT_LABEL,
  STATUSES,
  STATUS_LABEL,
} from '../labels'

const PAGE_SIZE = 10

function SortHeader({
  field,
  query,
  onSort,
}: {
  field: SortField
  query: TicketListQuery
  onSort: (field: SortField) => void
}) {
  const active = query.sort === field
  return (
    <th aria-sort={active ? (query.order === 'asc' ? 'ascending' : 'descending') : 'none'}>
      <button type="button" className="th-sort" onClick={() => onSort(field)}>
        {SORT_LABEL[field]}
        <span className="sort-arrow">{active ? (query.order === 'asc' ? '↑' : '↓') : ''}</span>
      </button>
    </th>
  )
}

/** All list state lives in the URL, so filters survive reloads and can be shared. */
function useListQuery(): [TicketListQuery, (patch: Record<string, string | undefined>) => void] {
  const [params, setParams] = useSearchParams()
  const query: TicketListQuery = {
    q: params.get('q') ?? undefined,
    status: (params.get('status') as Status) ?? undefined,
    priority: (params.get('priority') as Priority) ?? undefined,
    service: (params.get('service') as Service) ?? undefined,
    creator_id: params.get('creator_id') ?? undefined,
    mine: params.get('mine') === 'true' || undefined,
    sort: (params.get('sort') as SortField) ?? 'created_at',
    order: (params.get('order') as SortOrder) ?? 'desc',
    page: Number(params.get('page') ?? 1),
    page_size: PAGE_SIZE,
  }

  const update = (patch: Record<string, string | undefined>) => {
    const next = new URLSearchParams(params)
    for (const [k, v] of Object.entries(patch)) {
      if (v === undefined || v === '') next.delete(k)
      else next.set(k, v)
    }
    if (!('page' in patch)) next.delete('page') // any filter change goes back to page 1
    setParams(next, { replace: true })
  }

  return [query, update]
}

export function TicketsPage() {
  const [query, update] = useListQuery()
  const { data: me } = useMe()
  const { data: members } = useTeamMembers(me?.team.id)
  const { data, error, isPending, isFetching } = useTickets(query)

  const totalPages = data ? Math.max(1, Math.ceil(data.total / PAGE_SIZE)) : 1
  const hasFilters = !!(query.q || query.status || query.priority || query.service || query.creator_id || query.mine)

  const toggleSort = (field: SortField) => {
    if (query.sort === field) update({ order: query.order === 'asc' ? 'desc' : 'asc' })
    else update({ sort: field, order: field === 'title' ? 'asc' : 'desc' })
  }

  return (
    <section>
      <div className="page-head">
        <div>
          <h1>Tickets</h1>
          <p className="muted">Tickets de votre équipe. Vous pouvez modifier uniquement les vôtres.</p>
        </div>
        <Link to="/tickets/nouveau" className="btn btn-primary">
          + Nouveau ticket
        </Link>
      </div>
      <Flash />

      <div className="toolbar">
        <div className="segmented" role="group" aria-label="Portée">
          <button type="button" className={!query.mine ? 'active' : ''} onClick={() => update({ mine: undefined })}>
            Toute l'équipe
          </button>
          <button
            type="button"
            className={query.mine ? 'active' : ''}
            onClick={() => update({ mine: 'true', creator_id: undefined })}
          >
            Mes tickets
          </button>
        </div>
        <input
          type="search"
          className="search"
          placeholder="Rechercher dans le titre ou la description…"
          defaultValue={query.q ?? ''}
          onChange={(e) => update({ q: e.target.value || undefined })}
        />
        <select value={query.status ?? ''} onChange={(e) => update({ status: e.target.value })}>
          <option value="">Tous statuts</option>
          {STATUSES.map((s) => (
            <option key={s} value={s}>
              {STATUS_LABEL[s]}
            </option>
          ))}
        </select>
        <select value={query.priority ?? ''} onChange={(e) => update({ priority: e.target.value })}>
          <option value="">Toutes priorités</option>
          {PRIORITIES.map((p) => (
            <option key={p} value={p}>
              {PRIORITY_LABEL[p]}
            </option>
          ))}
        </select>
        <select value={query.service ?? ''} onChange={(e) => update({ service: e.target.value })}>
          <option value="">ADV et ADP</option>
          {SERVICES.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
        {!query.mine && (
          <select value={query.creator_id ?? ''} onChange={(e) => update({ creator_id: e.target.value })}>
            <option value="">Tous les créateurs</option>
            {members?.map((m) => (
              <option key={m.id} value={m.id}>
                {m.full_name}
              </option>
            ))}
          </select>
        )}
        {hasFilters && (
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() =>
              update({ q: undefined, status: undefined, priority: undefined, service: undefined, creator_id: undefined, mine: undefined })
            }
          >
            Réinitialiser
          </button>
        )}
      </div>

      {isPending ? (
        <Loading />
      ) : error ? (
        <ErrorBox error={error} />
      ) : data.items.length === 0 ? (
        <Empty>{hasFilters ? 'Aucun ticket ne correspond à ces filtres.' : 'Aucun ticket pour le moment.'}</Empty>
      ) : (
        <div className={`card table-wrap ${isFetching ? 'is-fetching' : ''}`}>
          <table className="table">
            <thead>
              <tr>
                <SortHeader field="title" query={query} onSort={toggleSort} />
                <SortHeader field="status" query={query} onSort={toggleSort} />
                <SortHeader field="priority" query={query} onSort={toggleSort} />
                <th>Service</th>
                <th>Créateur</th>
                <SortHeader field="created_at" query={query} onSort={toggleSort} />
                <SortHeader field="updated_at" query={query} onSort={toggleSort} />
              </tr>
            </thead>
            <tbody>
              {data.items.map((t) => (
                <tr key={t.id}>
                  <td className="cell-title">
                    <Link to={`/tickets/${t.id}`}>{t.title}</Link>
                    {t.can_edit && <span className="own-mark" title="Vous pouvez modifier ce ticket">✎</span>}
                  </td>
                  <td>
                    <StatusBadge status={t.status} />
                  </td>
                  <td>
                    <PriorityBadge priority={t.priority} />
                  </td>
                  <td>
                    <ServiceTag service={t.service} />
                  </td>
                  <td>{t.creator.id === me?.id ? <strong>Moi</strong> : t.creator.full_name}</td>
                  <td className="nowrap">{formatDate(t.created_at)}</td>
                  <td className="nowrap">{formatDate(t.updated_at)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="pagination">
            <span className="muted">
              {data.total} ticket{data.total > 1 ? 's' : ''} · page {data.page} / {totalPages}
            </span>
            <div>
              <button
                type="button"
                className="btn"
                disabled={data.page <= 1}
                onClick={() => update({ page: String(data.page - 1) })}
              >
                ← Précédent
              </button>
              <button
                type="button"
                className="btn"
                disabled={data.page >= totalPages}
                onClick={() => update({ page: String(data.page + 1) })}
              >
                Suivant →
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  )
}
