import { useState, type FormEvent } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { ApiError } from '../api/client'
import { useCreateTicket, useTicket, useUpdateTicket } from '../api/hooks'
import { DESCRIPTION_MAX, TITLE_MAX, type CreateTicketInput, type Priority, type Service, type Ticket } from '../api/types'
import { ErrorBox, Loading } from '../components/QueryStates'
import { PRIORITIES, PRIORITY_LABEL, SERVICE_LABEL, SERVICES } from '../labels'

const EMPTY: CreateTicketInput = { title: '', description: '', priority: 'Normal', service: 'ADV' }

/** /tickets/nouveau (create) and /tickets/:id/modifier (edit) share this page. */
export function TicketFormPage() {
  const { id } = useParams()
  return id ? <EditTicket id={id} /> : <TicketForm mode="create" initial={EMPTY} />
}

function EditTicket({ id }: { id: string }) {
  const { data: ticket, error, isPending } = useTicket(id)
  if (isPending) return <Loading />
  if (error) return <ErrorBox error={error} />
  if (!ticket.can_edit)
    return (
      <div className="state state-error" role="alert">
        Vous ne pouvez pas modifier ce ticket.
      </div>
    )
  return <TicketForm mode="edit" initial={ticket} ticket={ticket} />
}

interface FormProps {
  mode: 'create' | 'edit'
  initial: CreateTicketInput
  ticket?: Ticket
}

function TicketForm({ mode, initial, ticket }: FormProps) {
  const navigate = useNavigate()
  const [values, setValues] = useState<CreateTicketInput>({
    title: initial.title,
    description: initial.description,
    priority: initial.priority,
    service: initial.service,
  })
  const create = useCreateTicket()
  const update = useUpdateTicket(ticket?.id ?? '')
  const mutation = mode === 'create' ? create : update

  const set = <K extends keyof CreateTicketInput>(key: K, value: CreateTicketInput[K]) =>
    setValues((v) => ({ ...v, [key]: value }))

  const titleOk = values.title.trim().length > 0
  const descriptionOk = values.description.trim().length > 0
  const canSubmit = titleOk && descriptionOk && !mutation.isPending

  const onSubmit = (e: FormEvent) => {
    e.preventDefault()
    if (!canSubmit) return
    if (mode === 'create') {
      create.mutate(values, {
        onSuccess: (t) => navigate(`/tickets/${t.id}`, { state: { flash: 'Ticket créé.' } }),
      })
    } else if (ticket) {
      // Send only what changed.
      const changes = Object.fromEntries(
        (Object.keys(values) as (keyof CreateTicketInput)[])
          .filter((k) => values[k] !== ticket[k])
          .map((k) => [k, values[k]]),
      )
      if (Object.keys(changes).length === 0) {
        navigate(`/tickets/${ticket.id}`)
        return
      }
      update.mutate(changes, {
        onSuccess: (t) => navigate(`/tickets/${t.id}`, { state: { flash: 'Ticket modifié.' } }),
      })
    }
  }

  const backTo = ticket ? `/tickets/${ticket.id}` : '/tickets'
  const apiError = mutation.error instanceof ApiError ? mutation.error.message : mutation.error ? 'Erreur inattendue.' : null

  return (
    <section>
      <Link to={backTo} className="back">
        ← {ticket ? 'Retour au ticket' : 'Retour aux tickets'}
      </Link>
      <form className="card form" onSubmit={onSubmit} noValidate>
        <h1>{mode === 'create' ? 'Nouveau ticket' : 'Modifier le ticket'}</h1>
        {mode === 'create' && (
          <p className="muted">Le ticket sera rattaché à votre équipe, avec le statut « Ouvert ».</p>
        )}

        <label className="field">
          <span className="field-label">Titre</span>
          <input
            value={values.title}
            maxLength={TITLE_MAX}
            onChange={(e) => set('title', e.target.value)}
            placeholder="Ex. Demande d'avoir pour le client Altera"
            autoFocus
            required
          />
          <span className="field-hint">
            {values.title.length} / {TITLE_MAX}
          </span>
        </label>

        <label className="field">
          <span className="field-label">Description</span>
          <textarea
            value={values.description}
            maxLength={DESCRIPTION_MAX}
            rows={7}
            onChange={(e) => set('description', e.target.value)}
            placeholder="Détaillez la demande : contexte, références, ce qui est attendu."
            required
          />
          <span className="field-hint">
            {values.description.length} / {DESCRIPTION_MAX}
          </span>
        </label>

        <div className="field-row">
          <label className="field">
            <span className="field-label">Service destinataire</span>
            <select value={values.service} onChange={(e) => set('service', e.target.value as Service)}>
              {SERVICES.map((s) => (
                <option key={s} value={s}>
                  {SERVICE_LABEL[s]}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span className="field-label">Priorité</span>
            <select value={values.priority} onChange={(e) => set('priority', e.target.value as Priority)}>
              {PRIORITIES.map((p) => (
                <option key={p} value={p}>
                  {PRIORITY_LABEL[p]}
                </option>
              ))}
            </select>
          </label>
        </div>

        {apiError && <p className="form-error">{apiError}</p>}

        <div className="form-actions">
          <Link to={backTo} className="btn">
            Annuler
          </Link>
          <button type="submit" className="btn btn-primary" disabled={!canSubmit}>
            {mutation.isPending ? 'Enregistrement…' : mode === 'create' ? 'Créer le ticket' : 'Enregistrer'}
          </button>
        </div>
      </form>
    </section>
  )
}
