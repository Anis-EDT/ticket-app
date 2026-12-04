// Mirror of backend/src/dto.rs. Keep both in sync.

export type Status = 'Open' | 'InProgress' | 'Done'
export type Priority = 'Low' | 'Normal' | 'High' | 'Critical'
export type Service = 'ADV' | 'ADP'
export type Role = 'admin' | 'agent'
export type SortField = 'created_at' | 'updated_at' | 'priority' | 'status' | 'title'
export type SortOrder = 'asc' | 'desc'

export interface UserSummary {
  id: string
  full_name: string
}

export interface TeamSummary {
  id: string
  name: string
}

export interface User {
  id: string
  first_name: string
  last_name: string
  full_name: string
  email: string
  business_role: string
  role: Role
  must_change_password: boolean
  is_active: boolean
  team: TeamSummary
}

export interface Me extends User {
  permissions: { can_manage_team: boolean }
}

export interface Ticket {
  id: string
  title: string
  description: string
  status: Status
  priority: Priority
  service: Service
  creator: UserSummary
  team: TeamSummary
  created_at: string
  updated_at: string
  can_edit: boolean
  can_delete: boolean
  /** Statuses the current user may move this ticket to (empty if read-only). */
  allowed_statuses: Status[]
}

export interface CreateTicketInput {
  title: string
  description: string
  priority: Priority
  service: Service
}

/** Only the fields present are changed. */
export type UpdateTicketInput = Partial<CreateTicketInput & { status: Status }>

export const TITLE_MAX = 150
export const DESCRIPTION_MAX = 5000

export interface Team {
  id: string
  name: string
  description: string
  admin: UserSummary
  member_count: number
  created_at: string
  updated_at: string
  can_manage: boolean
}

export interface Page<T> {
  items: T[]
  page: number
  page_size: number
  total: number
}

export interface TicketListQuery {
  q?: string
  status?: Status
  priority?: Priority
  service?: Service
  creator_id?: string
  mine?: boolean
  sort?: SortField
  order?: SortOrder
  page?: number
  page_size?: number
}

export interface CountItem<K> {
  key: K
  count: number
}

export interface DashboardStats {
  total: number
  by_status: { open: number; in_progress: number; done: number }
  by_priority: CountItem<Priority>[]
  by_service: CountItem<Service>[]
  by_team: { team_id: string; team_name: string; count: number }[]
  agent_activity: { user_id: string; full_name: string; team_name: string; tickets_created: number }[]
  created_by_month: CountItem<string>[]
}

export interface ApiErrorBody {
  error: { code: string; message: string }
}
