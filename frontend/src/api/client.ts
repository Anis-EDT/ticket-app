import type {
  ApiErrorBody,
  CreateTicketInput,
  DashboardStats,
  Me,
  Page,
  Team,
  Ticket,
  TicketListQuery,
  UpdateTicketInput,
  User,
} from './types'

export class ApiError extends Error {
  readonly status: number
  readonly code: string

  constructor(status: number, code: string, message: string) {
    super(message)
    this.status = status
    this.code = code
  }
}

type Method = 'GET' | 'POST' | 'PATCH' | 'DELETE'

async function request<T>(
  path: string,
  userId: string | null,
  method: Method = 'GET',
  body?: unknown,
): Promise<T> {
  const headers: Record<string, string> = { Accept: 'application/json' }
  if (userId) headers['X-User-Id'] = userId
  if (body !== undefined) headers['Content-Type'] = 'application/json'

  const res = await fetch(`/api/v1${path}`, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  if (!res.ok) {
    let code = 'http_error'
    let message = `Erreur ${res.status}`
    try {
      const body = (await res.json()) as ApiErrorBody
      code = body.error.code
      message = body.error.message
    } catch {
      // non-JSON error body (e.g. backend down, proxy error)
    }
    throw new ApiError(res.status, code, message)
  }
  if (res.status === 204) return undefined as T
  return (await res.json()) as T
}

function toQueryString(query: TicketListQuery): string {
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== '' && value !== false) params.set(key, String(value))
  }
  const s = params.toString()
  return s ? `?${s}` : ''
}

export const api = {
  devUsers: () => request<User[]>('/dev/users', null),
  me: (userId: string) => request<Me>('/me', userId),
  tickets: (userId: string, query: TicketListQuery) =>
    request<Page<Ticket>>(`/tickets${toQueryString(query)}`, userId),
  ticket: (userId: string, id: string) => request<Ticket>(`/tickets/${id}`, userId),
  team: (userId: string, id: string) => request<Team>(`/teams/${id}`, userId),
  teamMembers: (userId: string, id: string) => request<User[]>(`/teams/${id}/members`, userId),
  dashboard: (userId: string) => request<DashboardStats>('/dashboard/stats', userId),

  createTicket: (userId: string, input: CreateTicketInput) =>
    request<Ticket>('/tickets', userId, 'POST', input),
  updateTicket: (userId: string, id: string, input: UpdateTicketInput) =>
    request<Ticket>(`/tickets/${id}`, userId, 'PATCH', input),
  deleteTicket: (userId: string, id: string) => request<void>(`/tickets/${id}`, userId, 'DELETE'),
}
