# Données de test (fixtures)

Fichiers JSON dans `backend/fixtures/`, chargés en mémoire au démarrage de l'API.
Tu peux les modifier à la main ; il suffit de relancer `cargo run`.

## Équipes

| Équipe | id | Admin |
|---|---|---|
| Équipe Commerciale Paris (équipe pilote) | `10000000-0000-4000-8000-000000000001` | Claire Martin |
| Équipe Lyon | `10000000-0000-4000-8000-000000000002` | Nicolas Robert |
| Équipe Lille | `10000000-0000-4000-8000-000000000003` | Isabelle Laurent |

## Utilisateurs utiles pour tester

| Nom | id (header `X-User-Id`) | Équipe | Rôle | À tester |
|---|---|---|---|---|
| Claire Martin | `20000000-0000-4000-8000-000000000001` | Paris | TeamAdmin | peut modifier tous les tickets de Paris |
| Julien Bernard | `20000000-0000-4000-8000-000000000002` | Paris | Agent | modifie seulement ses tickets |
| Sophie Dubois | `20000000-0000-4000-8000-000000000003` | Paris | Agent (RH) | |
| Thomas Petit | `20000000-0000-4000-8000-000000000006` | Paris | Agent | **désactivé** → 401 |
| Nicolas Robert | `20000000-0000-4000-8000-000000000007` | Lyon | TeamAdmin | ne voit rien de Paris |
| Isabelle Laurent | `20000000-0000-4000-8000-000000000010` | Lille | TeamAdmin | |

12 utilisateurs, 40 tickets (dont 4 supprimés logiquement : `deleted_at` renseigné).

## Tickets utilisés par les tests

| id | Particularité |
|---|---|
| `30000000-0000-4000-8000-000000000001` | Paris, créé par Julien |
| `30000000-0000-4000-8000-000000000004` | Paris, créé par une collègue (lecture seule pour Julien) |
| `30000000-0000-4000-8000-000000000023` | Lyon |
| `30000000-0000-4000-8000-000000000006` | Paris, supprimé logiquement |

Si tu modifies ces tickets-là, mets à jour `backend/tests/api.rs`.

## Tester l'API à la main

```bash
curl -H "X-User-Id: 20000000-0000-4000-8000-000000000002" "http://localhost:3001/api/v1/tickets?status=Open&sort=priority"
```
