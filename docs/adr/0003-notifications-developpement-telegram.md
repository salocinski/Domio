# ADR 0003 — Notifications de développement par Telegram

- **Statut** : proposé (à valider par le propriétaire à la fusion de la PR)
- **Date** : 2026-12-08
- **Portée** : **outillage de développement** — hors produit, aucun effet sur l'application livrée
- **Carte** : DOM-074
- **Complète** : [ADR 0002](0002-stack-mobile-backend-infra.md) (stack) et [ADR 0001](0001-sauvegarde-et-restauration.md) (données locales)

## 1. Contexte

Pendant le développement, l'application tourne **sur le PC** (serveur de développement Expo,
émulateur Android ou téléphone en dev client) et des agents Claude Code travaillent sur les
cartes ATLAS. Le propriétaire veut être prévenu **sur son mobile** quand un agent termine,
est bloqué ou attend une décision, sans rester devant le PC.

Il faut donc un lien PC → mobile, gratuit, sans compte supplémentaire à gérer côté produit.

Ce besoin est **distinct** du produit : l'application Domio n'envoie rien à un serveur
(ADR 0001) et ses rappels utilisateur sont des notifications **locales** (ADR 0002).

## 2. Décision

Utiliser un **bot Telegram** comme canal de notification à sens unique, du PC vers le mobile
du propriétaire.

```
 Agent Claude Code ──(hook Stop / Notification)──> script local de notification
                                                          │  HTTPS POST
                                                          ▼
                                    api.telegram.org  (Bot API, sendMessage)
                                                          │
                                                          ▼
                                       application Telegram du mobile
```

- **Déclencheur** : un hook Claude Code (`Stop`, `Notification`) défini dans les réglages
  **locaux** de l'utilisateur, non versionnés.
- **Émetteur** : un petit script local qui lit le message sur l'entrée standard et appelle
  `https://api.telegram.org/bot<JETON>/sendMessage`. Le script (à venir, hors de cette
  carte) ne contient aucun secret et sera versionné dans `scripts/`.
- **Destinataire** : une conversation privée entre le propriétaire et son bot.
- **Application sur le PC** : inchangée. Elle ne parle pas à Telegram ; seuls les agents et
  l'outillage de développement le font.

## 3. Secrets

Le dépôt est **public** : aucun secret n'y entre.

| Secret | Rôle | Emplacement |
|---|---|---|
| `TELEGRAM_BOT_TOKEN` | jeton du bot (BotFather) | variable d'environnement utilisateur Windows, ou réglages locaux Claude Code non versionnés |
| `TELEGRAM_CHAT_ID` | identifiant de la conversation destinataire | idem |

- Un jeton exposé se révoque et se régénère dans BotFather (`/revoke`).
- Le bot ne répond qu'à son propriétaire : seul `TELEGRAM_CHAT_ID` reçoit des messages et
  aucune commande entrante n'est traitée (envoi seul, pas de lecture des messages).

## 4. Contenu des messages

Autorisé : numéro et titre de carte, état (terminé, bloqué, décision attendue), numéro et
lien de PR, résumé en une ligne.

**Interdit** : jetons, chemins ou contenu de fichiers `.env`, données personnelles,
contenu réel d'un utilisateur (adresse, photos, etc.). Telegram conserve l'historique et
les messages de bot ne sont **pas chiffrés de bout en bout**.

## 5. Fiabilité

- L'envoi est **non bloquant** : le script a un délai d'expiration court et termine toujours
  avec le code 0, pour qu'un échec réseau ne casse jamais un hook ni une session.
- Canal à sens unique : aucune garantie de livraison ni d'accusé de réception.
- Le PC doit être en ligne ; sinon la notification est perdue (pas de file d'attente).
- Limite de l'API Telegram : environ 1 message par seconde et par conversation. Les
  messages sont peu nombreux, aucun regroupement n'est prévu.

## 6. Alternatives écartées

| Option | Raison |
|---|---|
| **WhatsApp Business API** | compte Meta Business, modèles de messages approuvés, envois payants ; surdimensionné pour un usage personnel |
| **WhatsApp non officiel** (bibliothèques tierces) | contraire aux conditions d'utilisation, risque de bannissement du numéro |
| **ntfy.sh** | sans compte, mais les sujets sont publics (nom secret seulement) ; pas d'historique fiable |
| **Discord (webhook)** | possible, mais dépend d'un serveur Discord sans autre usage ici |

## 7. Hors périmètre

- Les notifications **destinées aux utilisateurs de Domio** (rappels de tâches, liens
  d'ajout à l'agenda, éventuels envois par messagerie) relèvent du produit et du PRD, pas de
  cet ADR. Elles restent locales au lancement ; tout envoi par serveur supposerait le compte
  (différé, DOM-002).
- Aucun service Telegram n'est requis par l'application livrée.

## 8. Conséquences

- Nouvelle dépendance **de développement** : un bot Telegram et deux variables
  d'environnement par poste.
- Aucune dépendance ajoutée au code de l'application.
- Reste à faire, hors de cette carte : écrire le script d'envoi, configurer les hooks, tester
  un message de bout en bout.
