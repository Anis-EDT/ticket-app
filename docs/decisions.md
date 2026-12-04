# Décisions sur les zones floues du cahier des charges

Le cahier des charges laisse plusieurs points ouverts. Voici ce qui a été retenu pour avancer.
Statut : **retenu** = implémenté ; **prévu** = s'appliquera en phase 2/3.
Change une ligne ici avant de demander à Claude Code de modifier le comportement.

| # | Sujet | Question | Décision | Statut |
|---|-------|----------|----------|--------|
| D1 | Cycle de vie | La section « cycle de vie » est absente (numérotation 6 → 8). | `Ouvert → En cours → Terminé`. Retours autorisés : `En cours → Ouvert`, `Terminé → En cours` (réouverture). Pas de `Ouvert → Terminé` direct. Transition refusée = 409. | retenu |
| D2 | Changement de statut | Qui change le statut ? | Le créateur et l'admin d'équipe (mêmes droits que la modification). ADV/ADP ne sont pas utilisateurs de l'app. | retenu |
| D3 | Affectation | « Update » mentionne l'affectation mais aucun champ assigné n'existe. | « Affecter » = choisir le service destinataire (ADV ou ADP). Pas de champ `assignee`. | retenu |
| D4 | Droits Team Admin | Peut-il modifier/supprimer les tickets de son équipe ? | Oui, tous les tickets de son équipe. Un agent : seulement les siens. Suppression = mêmes droits que modification. | retenu |
| D5 | Création des équipes | Aucun super-admin dans les acteurs. | Pas de super-admin pour l'instant : les équipes et leurs admins sont créés par les fixtures (puis un script de seed). À rediscuter si besoin d'une UI. | retenu |
| D6 | Appartenance | Un utilisateur peut-il être dans plusieurs équipes ? | Non, une seule équipe par utilisateur. | retenu |
| D7 | Rattachement d'un ticket | À quelle équipe appartient un ticket ? | À l'équipe du créateur au moment de la création (`team_id` stocké sur le ticket). | retenu |
| D8 | Visibilité inter-équipes | Que voit-on des autres équipes ? | Rien (ni tickets, ni membres). Un ticket d'une autre équipe répond 404, pas 403, pour ne pas révéler son existence. | retenu |
| D9 | Tableau de bord | « Activité des agents » sur un tableau identique pour tous. | Nombre de tickets créés par agent, toutes équipes, sans contenu de ticket. Plus : par statut, priorité, service, équipe, et créations par mois. | retenu |
| D10 | Comptes désactivés | Que deviennent-ils ? | Ne peuvent plus se connecter (401). Restent visibles dans la liste des membres (marqués « Désactivé ») et leurs tickets restent visibles. | retenu |
| D11 | Rôle métier | Liste fermée ou texte libre ? | Texte libre : il n'influence aucun droit. Seul le rôle applicatif (`TeamAdmin` / `Agent`) compte. | retenu |
| D12 | Session | Durée d'inactivité ? | ~~30 minutes, session côté serveur, cookie HttpOnly.~~ Remplacé par la spec « Authentification et autorisations » : JWT de 8 h, header `Authorization: Bearer`, stocké en localStorage, pas de refresh. | remplacé |
| D13 | Mot de passe oublié | Aucun service d'email mentionné. | ~~Jeton à usage unique par email.~~ Remplacé par la spec : réinitialisation par un admin (mot de passe temporaire), pas d'email. | remplacé |
| D14 | Recherche | Sur quels champs ? | Titre et description, insensible à la casse. Filtres : statut, priorité, service, créateur, « mes tickets ». Tri : création, mise à jour, priorité, statut, titre. | retenu |
| D15 | Saisie d'un ticket | Champs obligatoires et limites ? | Titre (1 à 150 caractères) et description (1 à 5 000) obligatoires, espaces de début/fin retirés. Un nouveau ticket est toujours « Ouvert », rattaché au créateur et à son équipe. | retenu |
| D16 | Refus d'une écriture | 403 ou 404 ? | Ticket visible mais pas modifiable (collègue) → 403. Autre équipe ou déjà supprimé → 404, comme en lecture. | retenu |
| D17 | Rôles | La spec auth définit `admin` / `agent` globaux, l'existant `TeamAdmin` / `Agent` par équipe. | Un seul champ `role` : `admin` \| `agent`. Les admins d'équipe des fixtures deviennent `admin`. `admin` = gestion des comptes + droits d'un agent. | retenu |
| D18 | Visibilité des tickets | La spec auth : « l'agent voit et traite tous les tickets ». | Tout utilisateur connecté lit, modifie et supprime tous les tickets, toutes équipes confondues. Remplacera D4, D8 et D16 à l'étape 5 de l'auth. | prévu (étape 5) |
| D19 | Équipe d'un compte | La spec auth ne donne pas d'équipe aux comptes, l'existant l'exige (D6). | Le premier admin (variables d'env) rejoint la première équipe par ordre alphabétique, ou une équipe « Administration » créée si la base n'en a aucune. Un compte créé par un admin rejoint l'équipe de cet admin. | retenu |
| D20 | Format du modèle users | La spec propose `_id` ObjectId, `name`, `active`, camelCase. | Conventions du projet conservées : `_id` UUID en string, `first_name`/`last_name`, `is_active`, snake_case (`password_hash`, `must_change_password`), routes sous `/api/v1`. | retenu |
