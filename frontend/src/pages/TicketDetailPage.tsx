import { useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { ApiError } from '../api/client'
import { useDeleteTicket, useTicket, useUpdateTicket } from '../api/hooks'
import type { Status } from '../api/types'
import { PriorityBadge, StatusBadge } from '../components/Badges'
import { ConfirmDialog } from '../components/ConfirmDialog'
import { Flash } from '../components/Flash'
import { ErrorBox, Loading } from '../components/QueryStates'
import { formatDateTime, SERVICE_LABEL, statusActionLabel } from '../labels'

const errorText = (e: unknown) => (e instanceof ApiError ? e.message : e ? 'Erreur inattendue.' : null)

export function TicketDetailPage() {
  const { id = '' } = useParams()
  const navigate = useNavigate()
  const { data: t, error, isPending } = useTicket(id)
  const updateStatus = useUpdateTicket(id)
  const remove = useDeleteTicket(id)
  const [confirming, setConfirming] = useState(false)

  const changeStatus = (status: Status) => updateStatus.mutate({ status })
  const onDelete = () =>
    remove.mutate(undefined, {
      onSuccess: () => navigate('/tickets', { state: { flash: 'Ticket supprimé.' } }),
    })

  return (
    <section>
      <Link to="/tickets" className="back">
        ← Retour aux tickets
      </Link>
      <Flash />
      {isPending ? (
        <Loading />
      ) : error ? (
        <ErrorBox error={error} />
      ) : (
        <div className="detail">
          <div className="card detail-main">
            <div className="detail-head">
              <h1>{t.title}</h1>
              <div className="actions">
                {t.can_edit ? (
                  <Link to={`/tickets/${t.id}/modifier`} className="btn">
                    Modifier
                  </Link>
                ) : (
                  <LockedButton label="Modifier" />
                )}
                {t.can_delete ? (
                  <button type="button" className="btn btn-danger" onClick={() => setConfirming(true)}>
                    Supprimer
                  </button>
                ) : (
                  <LockedButton label="Supprimer" danger />
                )}
              </div>
            </div>
            <div className="badges-row">
              <StatusBadge status={t.status} />
              <PriorityBadge priority={t.priority} />
            </div>

            {t.allowed_statuses.length > 0 && (
              <div className="status-actions">
                <span className="muted">Changer le statut :</span>
                {t.allowed_statuses.map((s) => (
                  <button
                    key={s}
                    type="button"
                    className={`btn ${s === 'Done' ? 'btn-primary' : ''}`}
                    disabled={updateStatus.isPending}
                    onClick={() => changeStatus(s)}
                  >
                    {statusActionLabel(t.status, s)}
                  </button>
                ))}
              </div>
            )}
            {updateStatus.error && <p className="form-error">{errorText(updateStatus.error)}</p>}

            <h2 className="section-label">Description</h2>
            <p className="description">{t.description}</p>
            {!t.can_edit && (
              <p className="notice">
                Lecture seule : ce ticket a été créé par {t.creator.full_name}. Seuls son créateur et l'admin
                d'équipe peuvent le modifier.
              </p>
            )}
          </div>
          <aside className="card detail-side">
            <dl>
              <dt>Service</dt>
              <dd>{SERVICE_LABEL[t.service]}</dd>
              <dt>Créateur</dt>
              <dd>{t.creator.full_name}</dd>
              <dt>Équipe</dt>
              <dd>{t.team.name}</dd>
              <dt>Créé le</dt>
              <dd>{formatDateTime(t.created_at)}</dd>
              <dt>Mis à jour le</dt>
              <dd>{formatDateTime(t.updated_at)}</dd>
              <dt>Identifiant</dt>
              <dd className="mono">{t.id}</dd>
            </dl>
          </aside>
        </div>
      )}
      {confirming && t && (
        <ConfirmDialog
          title="Supprimer ce ticket ?"
          message={`« ${t.title} » disparaîtra des listes et des statistiques.`}
          confirmLabel="Supprimer"
          pending={remove.isPending}
          error={errorText(remove.error)}
          onConfirm={onDelete}
          onCancel={() => setConfirming(false)}
        />
      )}
    </section>
  )
}

function LockedButton({ label, danger }: { label: string; danger?: boolean }) {
  return (
    <span title="Seuls le créateur et l'admin d'équipe peuvent faire cette action">
      <button type="button" className={`btn ${danger ? 'btn-danger' : ''}`} disabled>
        🔒 {label}
      </button>
    </span>
  )
}
