# Espacement et agencement (DOM-111)

État des lieux et règles du 2026-12-25, **validées par le propriétaire puis appliquées** (les constats ci-dessous décrivent l'état avant).
Captures « après » : `docs/captures/DOM-111/apres-*.png`. Vue Saisons, fiche de guide, composants, documents et garanties non capturés.
Captures « avant » : `docs/captures/DOM-111/` (Edge sans fenêtre, données fictives, 1100 px et 600 px de large).
Non capturés : formulaires de propriété et de composant, documents et garanties, vues Mois et Saisons, fiche de guide.

## Constats

| # | Écran | Problème |
|---|---|---|
| 1 | Planificateur | Statut, « en retard » et boutons passent à la ligne sans ordre ; séparateurs « · » orphelins ; lignes très hautes. |
| 2 | Interventions | Blocs collés (bouton d'ajout et « Dépenses », « Filtres », « Sécurité ») ; commentaire et boutons mal alignés. |
| 3 | Interventions | Trois tableaux pleine largeur : la colonne « Total » change de place, montants alignés à gauche. |
| 4 | Guides | Filet parasite sous les cartes (bordure des listes héritée). |
| 5 | Navigation | Écart doublé entre onglets (`gap` + marge `button + button`) ; pastilles dans une pastille ; forme irrégulière en fenêtre étroite. |
| 6 | Accueil | La sauvegarde occupe le premier écran avant le tableau de bord. |
| 7 | Propriétés | Quatre boutons de même poids ; « Supprimer » ne se distingue pas. |
| 8 | Onboarding | « Étape 1 sur 5 » a l'apparence d'un message de réussite. |

## Règles proposées

1. **Échelle** : jetons existants seulement. 8 px dans un groupe (libellé et champ), 16 px entre éléments d'un bloc, 24 px entre blocs et entre cartes, 32 px autour de la page.
2. **Espacement porté par le conteneur** (`gap`), à la place des marges au cas par cas.
3. **Proximité** : ce qui va ensemble est plus proche que ce qui est distinct.
4. **Listes** : information à gauche, statut et actions à droite, alignés d'une ligne à l'autre ; en dessous en fenêtre étroite.
5. **Boutons** : une action principale par bloc ; action destructrice en dernier, style danger.
6. **Tableaux** : montants et nombres alignés à droite ; petits tableaux côte à côte.
7. **Formulaires** : une colonne ; champs courts liés côte à côte.
8. **Navigation** : barre d'onglets simple, écart de 8 px.
9. **Accueil** : tableau de bord d'abord, sauvegarde compacte ensuite (le rappel reste visible).
10. **Accessibilité** : cibles de 40 px, focus visible et charte graphique conservés.
