# Gestion des tickets

Application de gestion des tickets (cf. `docs/spec.md`). Consultation, **création, modification, changement de
statut et suppression des tickets**. Pas encore de vraie authentification. Stockage au choix : données de test en
mémoire (les écritures sont perdues au redémarrage) ou **MongoDB**.

- `backend/` : API Rust (Axum), stockage en mémoire (`backend/fixtures/*.json`) ou MongoDB
- `frontend/` : React + TypeScript (Vite)

## Prérequis

- Rust **1.82 ou plus** : `rustup update` (sous Windows, rustup demande les « C++ build tools » de Visual Studio : accepte)
- Node.js **22 ou plus** (Vite 8 ne démarre pas avec Node 20.9)
- MongoDB (optionnel) si tu veux `REPO=mongo`

## Configurer MongoDB (optionnel)

Sans configuration, l'API tourne en mémoire sur les fixtures. Pour utiliser MongoDB :

```powershell
cd backend
copy .env.example .env      # puis mets le vrai mot de passe dans .env
cargo run --bin seed        # charge les fixtures dans Mongo (refuse si des données existent)
cargo run --bin seed -- --reset   # vide teams/users/tickets puis recharge
```

`REPO=mongo` dans `.env` active MongoDB ; `REPO=memory` revient aux fixtures.
Au démarrage, le log indique le stockage utilisé : `storage: mongo (database: ticket_app)`.

## Lancer le projet (2 terminaux)

```bash
# Terminal 1 : API sur http://localhost:3001
cd backend
cargo run

# Terminal 2 : front sur http://localhost:5173
cd frontend
npm install
npm run dev
```

Ouvre http://localhost:5173. En haut à droite, le menu **DEV** permet de choisir l'utilisateur
« connecté » : l'interface et les droits changent en conséquence (voir `docs/fixtures.md`).

Le premier `cargo run` télécharge et compile les dépendances : compte 1 à 3 minutes.

## Tests et qualité

```bash
cd backend
cargo test                       # 35 tests : règles, couche Mongo, lecture et écriture via l'API (en mémoire)

# Les 23 tests d'API (lecture + écriture) contre MongoDB, sur une base fraîchement seedée :
cargo run --bin seed -- --reset
$env:TEST_REPO="mongo"; cargo test --tests; Remove-Item Env:TEST_REPO
cargo clippy -- -D warnings
cargo fmt --check

cd frontend
npm run lint
npm run build
```

## Ce qui marche

- Tableau de bord global : totaux, répartition par statut, équipe, priorité, service, mois, activité des agents
- Liste des tickets de l'équipe : recherche, filtres, tri, pagination, « Mes tickets », filtres conservés dans l'URL
- Création d'un ticket (titre, description, service ADV/ADP, priorité)
- Détail d'un ticket : boutons de changement de statut selon le cycle de vie, modification, suppression avec confirmation
- Les actions n'apparaissent que pour le créateur et l'admin d'équipe ; l'API les refuse aux autres (403)
- Page équipe : infos et membres (rôle métier, rôle applicatif, statut)
- Isolation entre équipes et respect des droits, appliqués côté API

## Documentation

- `docs/spec.md` : cahier des charges
- `docs/decisions.md` : choix faits là où le cahier des charges est flou
- `docs/architecture.md` : structure, endpoints, matrice des droits, plan MongoDB
- `docs/fixtures.md` : utilisateurs et tickets de test
- `CLAUDE.md` : instructions lues par Claude Code à chaque session

## Suite (prompts à donner à Claude Code)

1. ~~Écritures des tickets~~ : fait (POST, PATCH, DELETE dans les deux stockages, formulaires et actions dans le front).
2. **Gestion d'équipe** : « Ajoute la gestion des membres pour le Team Admin (ajout, modification du rôle
   métier/applicatif, désactivation), API + écran Mon équipe. »
3. ~~MongoDB~~ : fait (`repo/mongo.rs`, `cargo run --bin seed`, `REPO=memory|mongo`).
   Pour les écritures, il faudra les implémenter dans les deux repos.
4. **Authentification** : « Remplace X-User-Id par une connexion email/mot de passe (argon2), une session
   serveur avec expiration après 30 min d'inactivité, la déconnexion et la réinitialisation du mot de
   passe (D12, D13). Supprime /dev/users et le sélecteur DEV. »
