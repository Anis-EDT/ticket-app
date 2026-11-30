// TanStack Query hooks. The current user id is part of every query key, so switching
// user in the dev switcher automatically refetches everything with the new permissions.

import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useCurrentUserId } from '../dev/currentUserContext'
import { api } from './client'
import type { CreateTicketInput, TicketListQuery, UpdateTicketInput } from './types'

function useUser(): string {
  const { userId } = useCurrentUserId()
  if (!userId) throw new Error('No current user selected')
  return userId
}

export function useDevUsers() {
  return useQuery({ queryKey: ['dev-users'], queryFn: api.devUsers, staleTime: Infinity })
}

export function useMe() {
  const userId = useUser()
  return useQuery({ queryKey: ['me', userId], queryFn: () => api.me(userId) })
}

export function useTickets(query: TicketListQuery) {
  const userId = useUser()
  return useQuery({
    queryKey: ['tickets', userId, query],
    queryFn: () => api.tickets(userId, query),
    placeholderData: keepPreviousData, // no flicker when paging/filtering
  })
}

export function useTicket(id: string) {
  const userId = useUser()
  return useQuery({ queryKey: ['ticket', userId, id], queryFn: () => api.ticket(userId, id) })
}

export function useTeam(id: string | undefined) {
  const userId = useUser()
  return useQuery({
    queryKey: ['team', userId, id],
    queryFn: () => api.team(userId, id!),
    enabled: !!id,
  })
}

export function useTeamMembers(id: string | undefined) {
  const userId = useUser()
  return useQuery({
    queryKey: ['team-members', userId, id],
    queryFn: () => api.teamMembers(userId, id!),
    enabled: !!id,
  })
}

export function useDashboard() {
  const userId = useUser()
  return useQuery({ queryKey: ['dashboard', userId], queryFn: () => api.dashboard(userId) })
}

// ---------- writes ----------
// After any write, lists, the ticket itself and the dashboard are refetched.

function useInvalidateTickets() {
  const queryClient = useQueryClient()
  return () =>
    Promise.all(
      ['tickets', 'ticket', 'dashboard'].map((key) => queryClient.invalidateQueries({ queryKey: [key] })),
    )
}

export function useCreateTicket() {
  const userId = useUser()
  const invalidate = useInvalidateTickets()
  return useMutation({
    mutationFn: (input: CreateTicketInput) => api.createTicket(userId, input),
    onSuccess: invalidate,
  })
}

export function useUpdateTicket(id: string) {
  const userId = useUser()
  const invalidate = useInvalidateTickets()
  return useMutation({
    mutationFn: (input: UpdateTicketInput) => api.updateTicket(userId, id, input),
    onSuccess: invalidate,
  })
}

export function useDeleteTicket(id: string) {
  const userId = useUser()
  const queryClient = useQueryClient()
  const invalidate = useInvalidateTickets()
  return useMutation({
    mutationFn: () => api.deleteTicket(userId, id),
    onSuccess: async () => {
      // The detail query would 404 if refetched: drop it instead.
      queryClient.removeQueries({ queryKey: ['ticket', userId, id] })
      await invalidate()
    },
  })
}
