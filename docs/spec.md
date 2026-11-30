**CAHIER DES CHARGES**

Application de gestion des tickets

# 1. Présentation générale du projet

## 1.1. Contexte

Le projet consiste à concevoir et développer une application de gestion
des tickets permettant de centraliser le traitement des demandes d’une
société, tout en organisant les utilisateurs selon une structure
composée d’équipes et de profils utilisateurs.

## 1.2. Description de la solution

L’application propose un espace unique destiné aux administrateurs
d’équipe (Team Admin) et aux agents. Les interfaces et les droits
d’accès sont adaptés à chaque profil.

# 2. Objectifs du projet

Les objectifs principaux sont les suivants :

- Centraliser la gestion des tickets de la société.

- Organiser les équipes et leurs membres.

- Gérer les utilisateurs et leurs rôles métier et applicatifs.

- Permettre la création, la consultation, la modification et la
  suppression logique des tickets.

- Définir les droits d’accès selon le profil et le périmètre de chaque
  utilisateur.

- Permettre aux agents de consulter les tickets de leur équipe, tout en
  ne pouvant modifier que leurs propres tickets.

- Mettre à disposition un tableau de bord présentant les mêmes
  statistiques pour tous les utilisateurs.

# 3. Périmètre du projet

- Authentification, gestion des sessions et contrôle des accès.

- Gestion des équipes, des utilisateurs et des rôles.

- Gestion complète du cycle de vie des tickets (CRUD avec suppression
  logique).

- Tableau de bord statistique commun.

**Démarrage du projet :** dans un premier temps, l’application sera mise
en service avec une seule équipe, encadrée par un manager (Team Admin)
et composée de membres occupant différents postes (RH, ingénieurs
d’affaires, etc.). Tous les membres de l’équipe créeront des tickets à
destination des services ADV et ADP. D’autres équipes pourront être
ajoutées progressivement, l’application étant conçue pour les accueillir
sans modification de sa structure.

# 4. Acteurs du système

## 4.1. Team Admin — Administrateur d’équipe

Le Team Admin est responsable de la gestion d’une équipe au sein de la
société. Ses fonctionnalités sont :

- Consulter et modifier les informations de son équipe.

- Ajouter, modifier et retirer des membres de l’équipe.

- Attribuer ou gérer les rôles des membres, dans les limites de ses
  autorisations.

- Superviser les tickets relevant de son équipe.

- Suivre l’activité de son équipe.

## 4.2. Agent

L’agent est un utilisateur rattaché à une équipe. Il possède deux types
de rôles complémentaires : un rôle métier, qui décrit sa fonction (par
exemple RH, ingénieur d’affaires), et un rôle applicatif, qui détermine
ses autorisations dans le système. L’agent peut :

- Créer des tickets.

- Consulter ses propres tickets ainsi que tous les tickets de son
  équipe.

- Modifier uniquement ses propres tickets ; les tickets de ses collègues
  sont accessibles en lecture seule.

- Supprimer logiquement ses propres tickets, lorsque ses permissions le
  permettent.

- Suivre l’état d’avancement des tickets.

# 5. Organisation fonctionnelle

L’application repose sur l’organisation hiérarchique suivante :

**Application → Équipes → Team Admin et agents**

- L’application est utilisée par une société, qui peut contenir
  plusieurs équipes.

- Chaque équipe est administrée par un Team Admin et comprend plusieurs
  agents.

- Les membres d’une équipe occupent différents postes (RH, ingénieurs
  d’affaires, etc.). Quel que soit leur poste, tous peuvent créer des
  tickets à destination des services ADV et ADP.

L’accès aux informations est contrôlé par les rôles et les permissions
de l’utilisateur connecté.

# 6. Description des fonctionnalités

## 6.1. Authentification et gestion des accès

Le système doit permettre :

- L’authentification des utilisateurs (identifiant et mot de passe).

- La gestion des sessions, leur expiration après inactivité et la
  déconnexion.

- L’identification du profil de l’utilisateur et l’adaptation de
  l’interface à ses droits.

- La prise en compte des rôles métier et applicatifs.

- Le contrôle des autorisations lors de chaque opération.

- La restriction de l’accès aux données selon le périmètre autorisé.

- La réinitialisation sécurisée du mot de passe.

## 6.2. Gestion des équipes

Le système doit permettre :

- La création et la modification des équipes.

- La désignation d’un administrateur d’équipe.

- La consultation des membres d’une équipe.

- La gestion des agents rattachés à chaque équipe.

## 6.3. Gestion des utilisateurs et des rôles

Le système doit permettre :

- La création et la modification des comptes utilisateurs.

- Le rattachement des agents à leurs équipes.

- L’attribution d’un rôle métier à chaque agent.

- L’attribution d’un rôle applicatif à chaque utilisateur concerné.

- La gestion des autorisations associées aux rôles.

- La désactivation ou la suppression logique des comptes, selon les
  règles retenues.

## 6.4. Gestion des tickets

Le système doit proposer les opérations suivantes :

- **Create :** création d’un ticket.

- **Read :** consultation des tickets autorisés, avec recherche, tri,
  filtres et pagination.

- **Update :** modification d’un ticket, y compris le changement de
  statut et l’affectation.

- **Delete :** suppression logique d’un ticket.

### 6.4.1. Informations d’un ticket

| **Champ**               | **Description**                               |
|-------------------------|-----------------------------------------------|
| **id**                  | Identifiant unique généré automatiquement     |
| **Titre**               | Résumé court de la demande                    |
| **Description**         | Détail de la demande                          |
| **Statut**              | Ouvert, En cours, Terminé (voir cycle de vie) |
| **Priorité**            | Basse, Normale, Haute, Critique               |
| **Date de création**    | Horodatage automatique                        |
| **Date de mise à jour** | Horodatage de la dernière modification        |
| **Créateur**            | Utilisateur ayant créé le ticket              |
| **Service**             | Service qui va traiter le ticket : ADV ou ADP |

## 6.5. Tableau de bord et statistiques

Le tableau de bord permettra de visualiser les indicateurs de l’activité
de gestion des tickets. Les statistiques prévues comprennent :

- Le nombre total de tickets.

- Le nombre de tickets ouverts, en cours de traitement et terminés.

- La répartition des tickets par statut.

- La répartition des tickets par équipe.

- Le suivi de l’activité des agents, si les données nécessaires sont
  disponibles.

Les statistiques seront identiques pour tous les utilisateurs. Elles
seront présentées sous forme agrégée (compteurs et graphiques) et ne
donneront pas accès au contenu des tickets. Les opérations de gestion
des tickets resteront soumises aux permissions de chaque utilisateur.

# 8 . Architecture technique proposée

L’architecture suivante est proposée à titre indicatif ; elle pourra
être ajustée selon les contraintes de l’équipe de réalisation :

| **Couche**          | **Proposition** |
|---------------------|-----------------|
| **Front-end**       | Flutter         |
| **Back-end**        | RUST            |
| **Base de données** | MongoDB         |
