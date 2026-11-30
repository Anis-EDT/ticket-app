// DEV ONLY: which fixture user we're "logged in" as. Sent as X-User-Id.
// Replaced by a real session in phase 3.

const KEY = 'dev.currentUserId'

export function getCurrentUserId(): string | null {
  try {
    return localStorage.getItem(KEY)
  } catch {
    return null
  }
}

export function setCurrentUserId(id: string): void {
  try {
    localStorage.setItem(KEY, id)
  } catch {
    // storage unavailable: the choice just won't survive a reload
  }
}
