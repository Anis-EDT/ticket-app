# Architecture

```
ticket-app/
├── backend/            Rust · Axum
│   ├── fixtures/       données JSON (mode mémoire + source du seed Mongo)
│   ├── .env.example    REPO, MONGODB_URI, MONGODB_DB
│   ├── src/
│   │   ├── main.rs         démarrage : charge les fixtures, lance le serveur (port 3001)
│   │   ├── lib.rs          construit le Router (utilisé aussi par les tests)
│   │   ├── models.rs       modèle métier (= documents stockés)
│   │   ├── dto.rs          formes des réponses JSON (= frontend/src/api/types.ts)
│   │   ├── error.rs        AppError → réponse JSON {error:{code,message}}
│   │   ├── auth.rs         extracteur CurrentUser : Bearer JWT, utilisateur rechargé en base à chaque requête
│   │   ├── jwt.rs          émission / vérification des JWT (HS256, 8 h, JWT_SECRET)
│   │   ├── password.rs     hachage argon2id, règle des 8 caractères
│   │   ├── bootstrap.rs    création du premier admin (ADMIN_EMAIL / ADMIN_PASSWORD)
│   │   ├── permissions.rs  TOUTES les règles d'accès, fonctions pures + tests
│   │   ├── state.rs        AppState : Arc<dyn Repo> partagés entre requêtes
│   │   ├── repo/mod.rs     traits TeamRepo / UserRepo / TicketRepo
│   │   ├── repo/memory.rs  implémentation en mémoire depuis les fixtures
│   │   ├── repo/mongo.rs   implémentation MongoDB (+ format des documents, index)
│   │   ├── bin/seed.rs     `cargo run --bin seed [-- --reset]`
│   │   ├── services/       logique métier : droits + assemblage des DTO
│   │   └── routes/         handlers HTTP (fins : extraire → service → JSON)
│   └── tests/api.rs    tests de bout en bout sur les fixtures
└── frontend/           React · TS · Vite · React Router · TanStack Query · Recharts
    └── src/
        ├── api/            client fetch typé, types, hooks TanStack Query
        ├── dev/            sélecteur d'utilisateur (DEV uniquement)
        ├── components/     layout, badges, états chargement/erreur/vide
        └── pages/          Tableau de bord, Tickets, Détail ticket, Mon équipe
```

## Erreurs

`{"error":{"code","message"}}` · 400 `bad_request` (corps ou paramètres invalides, champ inconnu) · 401 `unauthorized` ·
403 `forbidden` · 403 `PASSWORD_CHANGE_REQUIRED` (mot de passe temporaire pas encore changé : toutes les routes sauf
`/auth/me` et `/auth/change-password`) · 404 `not_found` · 409 `conflict` (transition de statut interdite) · 500 `internal`.

## Extracteurs d'authentification (`auth.rs`)

| Extracteur | Exige | Utilisé par |
|---|---|---|
| `AuthUser` | token valide, compte actif (401 sinon) | `/auth/me`, `/auth/change-password` |
| `CurrentUser` | + mot de passe déjà changé (403 `PASSWORD_CHANGE_REQUIRED` sinon) | toutes les autres routes protégées |
| `AdminUser` | + rôle `admin` (403 `forbidden` sinon) | routes `/users` |

## Flux d'une requête

`GET /api/v1/tickets` → `routes::tickets::list` → extracteur `CurrentUser` (lit `X-User-Id`, 401 sinon)
→ `services::tickets::list` (force `team_id = équipe de l'utilisateur`) → `TicketRepo::search`
→ DTO enrichis (nom du créateur, `can_edit`, `can_delete` calculés par `permissions.rs`).

## Endpoints

| Méthode | Route | Notes |
|---|---|---|
| GET | `/api/v1/health` | public |
| POST | `/api/v1/auth/login` | public · `{email, password}` → `{token, expires_at, user}` · 401 `invalid_credentials` (même réponse si email inconnu ou mot de passe faux) ou `account_disabled` |
| GET | `/api/v1/auth/me` | utilisateur courant (jamais de hash), accessible même si `must_change_password` |
| POST | `/api/v1/auth/change-password` | `{current_password, new_password}` (≥ 8 caractères, différent de l'actuel) → utilisateur à jour, `must_change_password: false` · 400 si mot de passe actuel faux (pas 401 : le front se déconnecte sur 401) |
| GET | `/api/v1/me` | utilisateur courant + équipe + `can_manage_team` |
| GET | `/api/v1/tickets` | `q, status, priority, service, creator_id, mine, sort, order, page, page_size (≤100)` → `{items,page,page_size,total}` |
| GET | `/api/v1/tickets/{id}` | 404 si autre équipe ou supprimé ; `allowed_statuses` = statuts atteignables par l'utilisateur |
| POST | `/api/v1/tickets` | corps `{title, description, priority, service}` → 201 + ticket (statut Ouvert, équipe du créateur) |
| PATCH | `/api/v1/tickets/{id}` | corps partiel `{title?, description?, priority?, service?, status?}` → 200 ; 403 si pas le droit, 409 si transition interdite |
| DELETE | `/api/v1/tickets/{id}` | suppression logique → 204 ; 403 si pas le droit |
| GET | `/api/v1/teams/{id}` | sa propre équipe seulement |
| GET | `/api/v1/teams/{id}/members` | admin en premier, désactivés inclus |
| GET | `/api/v1/dashboard/stats` | identique pour tous, agrégats uniquement |
| GET | `/api/v1/dev/users` | DEV : alimente le sélecteur d'utilisateur, sans auth |

## Matrice des droits

| Action | Agent | Team Admin |
|---|---|---|
| Lire les tickets | son équipe | son équipe |
| Modifier / supprimer un ticket | les siens | tous ceux de son équipe |
| Voir l'équipe et ses membres | la sienne | la sienne |
| Gérer l'équipe (phase 2) | non | la sienne |
| Tableau de bord | global | global |

## MongoDB

`REPO=mongo` dans `backend/.env` → `AppState::from_mongo` (ping au démarrage, création des index).

Collections `teams`, `users`, `tickets`. Format stocké (défini uniquement dans `repo/mongo.rs`) :

| Élément | Stockage | Pourquoi |
|---|---|---|
| ids | UUID en **string** dans `_id` | lisible dans Compass / mongosh |
| dates | dates BSON | tri, `$dateToString` dans les stats |
| statut, priorité, service, rôle | strings (`"Open"`, `"ADV"`…) | lisible, filtrable |
| `priority_rank`, `status_rank` | entiers | trier par priorité : l'ordre alphabétique de « Critical, High, Low, Normal » serait faux |

Écritures : `insert_one` à la création, `replace_one` (document entier, rangs recalculés) pour la modification et
la suppression logique. En mode mémoire, les tickets sont derrière un `RwLock` et les écritures sont perdues au
redémarrage.

Index : `users.email` (unique), `users.team_id`, `tickets {team_id, deleted_at, created_at}`, `tickets.creator_id`.

Stats du tableau de bord : une seule agrégation `$match` + `$facet` (un `$group` par répartition).
Recherche texte : `$regex` insensible à la casse, avec échappement des caractères spéciaux.
