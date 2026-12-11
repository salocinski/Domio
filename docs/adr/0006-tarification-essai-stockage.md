# ADR 0006 — Tarification, période d'essai et limites de stockage

- **Statut** : proposé (valeurs chiffrées à valider par le propriétaire à la fusion de la PR)
- **Date** : 2026-12-11
- **Carte** : DOM-005
- **S'appuie sur** : PRD §8.1, §8.2, §15, [amendement v0.3](../prd/amendement-v0.3.md), [ADR 0001](0001-sauvegarde-et-restauration.md), [ADR 0004](0004-pivot-bureau-telegram.md), [ADR 0005](0005-schema-base-locale.md)
- **Alimente** : DOM-006 (accès après résiliation), futur carte de paiement

## 1. Contexte

Abonnement payant uniquement, sans offre gratuite permanente (PRD §8). Depuis l'ADR 0004 : application de bureau, un seul utilisateur, données et photos **locales** ; le paiement est différé (DOM-002). Cette décision fixe donc les valeurs commerciales et les limites, sans rien implémenter : aucun code de licence ni de facturation n'est écrit tant que le fournisseur de paiement n'est pas choisi.

## 2. Décision

### 2.1 Tarifs

| Formule | Prix TTC | Remarque |
|---|---|---|
| Mensuel | **4,99 €** / mois | résiliable à tout moment |
| Annuel | **49 €** / an | ≈ 2 mois offerts (−18 %) |

Devise unique : euro. Prix modifiables avant lancement ; un changement ultérieur ne s'applique qu'au renouvellement suivant.

### 2.2 Période d'essai

- **14 jours**, toutes fonctions ouvertes, sans carte bancaire demandée au démarrage (aucun compte n'existe, ADR 0004).
- Fin d'essai sans abonnement : l'application passe en **lecture seule** (voir §2.4), les données ne sont jamais supprimées.

### 2.3 Nombre de propriétés

- **Essai et abonnement : 3 propriétés maximum** au lancement.
- Une propriété supplémentaire = évolution tarifaire future, hors périmètre. La limite est vérifiée à la création d'une propriété (frontière de confiance : côté application uniquement, pas de serveur).

### 2.4 Stockage et conservation

Le stockage est local : le « quota » protège le disque de l'utilisateur et la taille des archives `.domio` (ADR 0001, point ouvert 4), il ne couvre aucun coût d'hébergement.

| Élément | Limite |
|---|---|
| Photos par tâche réalisée | 5 |
| Taille d'une photo | 10 Mio avant compression ; redimensionnée à 2 048 px (grand côté) à l'import |
| Photos totales par propriété | 500 |
| Volume photos total | 2 Gio ; avertissement à 80 % ; au-delà, nouvel ajout refusé avec message explicite |

Politique de conservation :
- Les données et photos restent sur le PC tant que l'utilisateur ne les supprime pas ; **aucune purge automatique**.
- Résiliation ou fin d'essai : accès en **lecture seule** et **export** (archive `.domio`) toujours possibles, sans limite de durée. Détail de l'accès par DOM-006.
- Suppression d'une propriété ou d'une photo : définitive après confirmation ; les archives déjà exportées ne sont pas gérées par l'application (ADR 0001 §10.5).
- Notifications Telegram : aucune conservation, aucun contenu stocké hors de l'appareil (ADR 0004).

## 3. Conséquences

- Les limites (3 propriétés, 5 photos/tâche, 500 photos/propriété, 2 Gio) sont des constantes à centraliser dans l'application lors de DOM-016 (propriétés) et de la carte photos ; la taille et l'empreinte sont déjà en base (`photo.taille`, ADR 0005).
- Aucun changement de schéma requis.
- Le paiement, la licence et la vérification d'essai restent à concevoir avec le fournisseur retenu ; le mécanisme d'essai local (date de première ouverture stockée dans `meta`) est facile à contourner. *shortcut:* acceptable pour un produit à utilisateur unique ; à durcir par une licence signée au choix du paiement.

## 4. Points ouverts pour le propriétaire

1. Valider ou ajuster 4,99 € / 49 € et les 14 jours.
2. 3 propriétés suffisent-elles pour la cible ?
3. Lecture seule après essai, ou blocage total (déconseillé : données de l'utilisateur).
