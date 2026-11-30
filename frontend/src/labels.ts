import type { AppRole, Priority, Service, SortField, Status } from './api/types'

export const STATUS_LABEL: Record<Status, string> = {
  Open: 'Ouvert',
  InProgress: 'En cours',
  Done: 'Terminé',
}

export const PRIORITY_LABEL: Record<Priority, string> = {
  Low: 'Basse',
  Normal: 'Normale',
  High: 'Haute',
  Critical: 'Critique',
}

export const SERVICE_LABEL: Record<Service, string> = {
  ADV: 'ADV — Administration des ventes',
  ADP: 'ADP — Administration du personnel',
}

export const ROLE_LABEL: Record<AppRole, string> = {
  TeamAdmin: "Admin d'équipe",
  Agent: 'Agent',
}

export const SORT_LABEL: Record<SortField, string> = {
  created_at: 'Date de création',
  updated_at: 'Dernière mise à jour',
  priority: 'Priorité',
  status: 'Statut',
  title: 'Titre',
}

export const STATUSES: Status[] = ['Open', 'InProgress', 'Done']
export const PRIORITIES: Priority[] = ['Low', 'Normal', 'High', 'Critical']
export const SERVICES: Service[] = ['ADV', 'ADP']

// Chart colors, aligned with the badge colors in index.css.
export const STATUS_COLOR: Record<Status, string> = {
  Open: '#2f6fed',
  InProgress: '#d48806',
  Done: '#2e9d5b',
}

export const PRIORITY_COLOR: Record<Priority, string> = {
  Low: '#8a94a6',
  Normal: '#2f6fed',
  High: '#e07b16',
  Critical: '#d64545',
}

const dateFmt = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium' })
const dateTimeFmt = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

export const formatDate = (iso: string) => dateFmt.format(new Date(iso))
export const formatDateTime = (iso: string) => dateTimeFmt.format(new Date(iso))

export function formatMonth(key: string): string {
  const [y, m] = key.split('-').map(Number)
  return new Intl.DateTimeFormat('fr-FR', { month: 'short', year: 'numeric' }).format(
    new Date(y, m - 1, 1),
  )
}

/** Button label for moving a ticket from `from` to `to`. */
export function statusActionLabel(from: Status, to: Status): string {
  if (to === 'InProgress') return from === 'Done' ? 'Rouvrir' : 'Démarrer'
  if (to === 'Done') return 'Terminer'
  return 'Remettre en « Ouvert »'
}
