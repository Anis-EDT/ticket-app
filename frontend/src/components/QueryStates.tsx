import { ApiError } from '../api/client'

export function Loading({ label = 'Chargement…' }: { label?: string }) {
  return (
    <div className="state" role="status">
      <span className="spinner" aria-hidden />
      {label}
    </div>
  )
}

export function ErrorBox({ error }: { error: unknown }) {
  let message = 'Une erreur inattendue est survenue.'
  if (error instanceof ApiError) {
    if (error.status === 404) message = "Cette ressource n'existe pas ou vous n'y avez pas accès."
    else if (error.status === 401) message = 'Utilisateur non reconnu ou désactivé.'
    else if (error.status >= 500 || error.code === 'http_error')
      message = "Le serveur ne répond pas. Vérifiez que l'API Rust tourne (cargo run)."
    else message = error.message
  }
  return (
    <div className="state state-error" role="alert">
      {message}
    </div>
  )
}

export function Empty({ children }: { children: React.ReactNode }) {
  return <div className="state state-empty">{children}</div>
}
