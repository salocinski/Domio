# Maquettes UX/UI des parcours clés (DOM-008)

- **Carte** : DOM-008 · **PRD** : v0.3 (§14 phase 0, §10 accessibilité) · **Plateforme** : application de bureau Windows (Tauri 2), un seul utilisateur.
- **Fichier** : [`maquettes.html`](maquettes.html) — maquette cliquable autonome (aucune dépendance), à ouvrir dans un navigateur. Bascule **FR / EN** en bas du menu.

## Parcours maquettés

| Critère de la carte | Écran | Remarque PRD v0.3 |
|---|---|---|
| Inscription | **Bienvenue** (premier lancement) | Pas de compte (ADR 0004, DOM-002) : « inscription » devient un assistant de 3 champs (langue, type de propriété, nom court) |
| Tableau de bord | **Tableau de bord** | En retard → cette semaine → ce mois-ci, plus une seule étape suggérée |
| Propriété | **Propriété** | Configuration progressive : essentiel obligatoire, le reste en questions facultatives |
| Planning | **Planning** | Liste, mois, saisons ; filtres catégorie et priorité ; statut = icône + texte |
| Fiche tâche | **Fiche tâche** | Pourquoi, niveau, durée, matériel, sécurité, échéance, source ; actions Je l'ai fait / Guide / Reporter |
| Intervention | **Intervention** | Date, auteur, note ; prochaine échéance recalculée affichée |
| Guide | **Guide** | Étapes numérotées, quand appeler un professionnel |
| (note v0.3) | **Paramètres Telegram** | Jeton, liaison, vérifier, tester, cadence, heure, consentement explicite (envoi désactivé par défaut, ADR 0004 §5) ; calqué sur `src/Parametres.tsx` |

## Navigation et hiérarchie (profil débutant)

- Menu latéral fixe à 8 entrées, vocabulaire courant (« Tableau de bord », « Planning »), page courante signalée (`aria-current`).
- Une action principale par écran (bouton plein) ; actions secondaires en contour.
- Parcours de base en 3 clics : Bienvenue → Tableau de bord → Fiche tâche → Intervention.
- Jargon évité ; chaque exigence est expliquée (« Pourquoi ? »).

**Validation** : les critères de lecture ci-dessus sont une revue heuristique. La validation par un vrai débutant (test à 3 tâches : trouver ce qui est en retard, marquer une tâche faite, activer Telegram) reste à faire par le propriétaire à la relecture de la PR.

## Accessibilité (PRD §10)

Contraste ≥ 4,5:1, focus visible, champs étiquetés, statut jamais par la couleur seule, langue déclarée (`lang`), menu étiqueté, navigation au clavier. Non vérifié : lecteur d'écran, zoom 200 %, thème sombre.

## Limites

Maquette basse fidélité : données fictives, pas de vue Mois/Saisons détaillée, ni gestion d'erreurs, ni écrans de composants, d'export ou de sauvegarde (cartes ultérieures). Les textes EN sont à relire (DOM-010).
