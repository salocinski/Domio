# Réalignement du tableau sur le PRD v0.2

- **Date** : 2026-12-08
- **Carte** : DOM-075
- **Cible** : `kanban.html` (tableau hors git, modifié via l'outil ATLAS)
- **Fondements** : [amendement v0.2](amendement-v0.2.md) (DOM-067, PR #5) ; [ADR 0001](../adr/0001-sauvegarde-et-restauration.md) ; [ADR 0002](../adr/0002-stack-mobile-backend-infra.md)

## 1. Objet

Appliquer la direction « mobile seul, données locales, sauvegarde par export » aux
cartes du tableau. Le lot offline-first et la synchronisation disparaissent ; le
backend, l'API et l'administration web ne sont plus des prérequis du MVP.

## 2. Cartes closes

| Carte | Sujet | Motif et remplacement |
|---|---|---|
| DOM-004 | Stratégie offline-first et résolution des conflits | Sans objet en local-first mono-appareil. Remplacée par DOM-003 (schéma local) et DOM-069 (sauvegarde/restauration par remplacement). |
| DOM-009 | API versionnée, PostgreSQL, stockage de fichiers | Réduite à zéro : aucun backend au lancement. Remplacée par le socle Expo (DOM-076). |
| DOM-048 | Synchronisation bidirectionnelle et idempotence | Abandonnée : aucune donnée métier côté serveur. |
| DOM-049 | Suppressions et détection des conflits | Abandonnée : pas de conflits inter-appareils. |
| DOM-050 | Résolution explicite des conflits | Abandonnée : la restauration remplace les données, sans fusion. |
| DOM-051 | Reprise après interruption et conservation des fichiers | Couverte par DOM-069 (export interrompu) et DOM-046/047 (écritures locales transactionnelles). |
| DOM-052 | Tests de résilience et de synchronisation | Couverte par DOM-069 (reprise/export) et DOM-059 (tests fonctionnels et de sécurité). |

## 3. Cartes requalifiées, conservées

| Carte | Nouveau périmètre |
|---|---|
| DOM-003 | Schéma de la base locale SQLCipher : entités, clés, relations, contraintes, UUID et version de schéma. Retrait de `SyncOperation` et des métadonnées de synchronisation. |
| DOM-012 | Cibles de performance locales et rapports de plantage Sentry sans donnée personnelle. Retrait des métriques et logs backend. |
| DOM-016 | Création de propriété locale, sans compte au lancement. Dépend du socle Expo et du schéma local, plus de DOM-013. |
| DOM-046 | Base locale chiffrée et consultation hors connexion. Retrait de « la première synchronisation exige une connexion ». |
| DOM-047 | Écriture locale transactionnelle et migrations. Retrait du journal des modifications de synchronisation. |
| DOM-069 | Sauvegarde et restauration ; dépend désormais du socle Expo et du schéma local. |

## 4. Dépendances corrigées

| Carte | Avant | Après |
|---|---|---|
| DOM-013 | DOM-002, DOM-009 | DOM-002 |
| DOM-016 | DOM-013 | DOM-003, DOM-076 |
| DOM-046 | DOM-004 | DOM-003, DOM-076 |
| DOM-047 | aucune | DOM-046 |
| DOM-069 | DOM-068 | DOM-003, DOM-068, DOM-076 |

## 5. Carte créée

**DOM-076 — Socle applicatif Expo** : initialisation React Native + Expo (dev client /
prebuild), TypeScript strict, ESLint/Prettier, Jest, structure `src/`, scripts npm,
vérification de SQLCipher et libsodium en build natif, extension de la CI.

## 6. Cartes différées

DOM-002 (fournisseur d'authentification et de paiement) reste ouverte mais différée avec
le compte. Ses dépendantes (DOM-013 à DOM-015, DOM-055 à DOM-057) restent bloquées
jusqu'à la décision de réintroduire un backend.

## 7. Points ouverts, hors périmètre de cette carte

- **DOM-053 à DOM-055** (administration web) : le PRD v0.2 §7.1 retire l'administration
  web. Ces cartes restent à réviser ou supprimer par le propriétaire.
- **DOM-011** : le critère « isolation des données entre comptes démontrée par un test »
  doit être remplacé par la protection locale (SQLCipher, trousseau, archive chiffrée).
- **DOM-037 et DOM-045** : vocabulaire à ajuster (« guides téléchargés » devient
  « guides embarqués » ; « resynchronisation au retour du réseau » disparaît).
- **Catalogue** : la question ouverte de l'amendement §4 (mise à jour sans serveur)
  impacte DOM-007 et DOM-022.
- **DOM-005 et DOM-006** (tarification, accès après résiliation) restent différées avec
  l'abonnement.
