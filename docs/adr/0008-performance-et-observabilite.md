# ADR 0008 — Objectifs de performance et observabilité locale

- **Statut** : proposé (à valider par le propriétaire à la fusion de la PR)
- **Date** : 2026-12-11
- **Carte** : DOM-012
- **S'appuie sur** : PRD §10, §11, §15, [amendement v0.3](../prd/amendement-v0.3.md) (§5, observabilité), [ADR 0004](0004-pivot-bureau-telegram.md) §3, [ADR 0002](0002-stack-mobile-backend-infra.md) (Sentry, remplacé ici)

## 1. Contexte

Application de bureau Tauri 2, base SQLCipher locale, aucun backend (v0.3). Les mesures de disponibilité serveur, métriques distantes et logs centralisés n'ont plus d'objet. Reste : fluidité de l'interface, rapidité du mode `--notify`, et détection des défaillances sans exfiltrer de donnée.

## 2. Décision — cibles de performance

Matériel de référence : PC Windows 10/11 d'entrée de gamme (2 cœurs, 8 Go, disque SATA), base de 65 tâches du catalogue + 500 entrées d'historique. Mesure : build release.

| Parcours | Cible | Plafond |
|---|---|---|
| Lancement à fenêtre utilisable (base déverrouillée) | ≤ 2 s | 4 s |
| Navigation entre écrans, ouverture d'une fiche | ≤ 150 ms | 300 ms |
| Lecture/écriture SQLite d'une action utilisateur | ≤ 50 ms | 150 ms |
| Défilement et saisie | 60 images/s, aucune image > 100 ms | — |
| Mode `--notify` de bout en bout (hors réseau) | ≤ 1 s | 2 s |
| Mode `--notify` avec envoi Telegram | délai réseau borné à 10 s, puis abandon et sortie | — |
| Export / restauration d'une base typique (< 50 Mo avec photos) | ≤ 10 s | 30 s |
| Mémoire de la fenêtre ouverte | ≤ 300 Mo | 500 Mo |

Ces valeurs sont des **cibles de départ** : elles sont mesurées sur le matériel de référence au premier jalon utilisable (M1), puis ajustées par amendement de cet ADR. Un dépassement du plafond bloque la fusion de la carte concernée.

## 3. Décision — observabilité

**Sentry est abandonné** (réponse à la question ouverte de l'amendement v0.3) : sans backend ni compte, un service tiers exigerait un consentement (Loi 25), un envoi hors Canada et une dépendance, pour un gain faible. À la place, un **journal local**.

- Fichier `domio.journal` dans le dossier de données de l'application, une ligne `secondes_unix<TAB>code` ; rotation à 256 Kio, une archive `.1`.
- **Codes fixes uniquement** : jamais de contenu métier, adresse, photo, jeton, identifiant de conversation, ni message d'erreur réseau brut.
- Évènements consignés : plantage (panic), échec d'envoi Telegram (`telegram_test_echec` ; les codes de `--notify` s'ajoutent avec sa carte), échec d'ouverture ou de migration de la base.
- L'écriture ne peut jamais échouer bruyamment ni bloquer (ADR 0004 §3).
- Rien n'est transmis. Pour un support, l'utilisateur peut joindre le fichier volontairement (écran Paramètres, carte à créer).
- Indicateur « taux d'échec d'envoi Telegram » (amendement §3) : calculé localement à partir du journal.

## 4. Conséquences

- Implémenté ici : `src-tauri/src/journal.rs` (init, capture des panics, rotation, test), branché sur `telegram_tester`.
- À brancher par les cartes concernées : `--notify` (succès/échec/abandon), échec de migration (`db.rs`).
- Un banc de mesure des cibles du §2 reste à écrire au jalon M1.
- Non vérifié ici : compilation complète de `lib.rs` (Perl natif requis pour OpenSSL absent de ce poste) ; seul le module `journal` a été compilé et testé isolément.

## 5. Points ouverts pour le propriétaire

1. Valider les cibles chiffrées du §2 (matériel de référence compris).
2. Confirmer l'abandon de Sentry au profit du journal local.
