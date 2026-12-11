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

## Direction visuelle

Appliquée d'après la charte graphique v1.0 et le kit graphique (`CHARTE GRAPHIQUE DOMIO.docx` et `KIT GRAPHIQUE DOMIO.docx`, à la racine du dépôt) : concept « Nature & saisons », vert forêt `#315B49` en couleur permanente (menu, boutons), couleurs saisonnières (sauge, ambre, terracotta, bleu doux) en accents, fond ivoire `#F4F0E6`, texte charbon végétal `#29362F`, dégradé saisonnier à 135°, Manrope (Lora pour la signature), tokens du kit. Menu horizontal en haut ; deux styles au choix : **Doux** (pilules, coins arrondis, bandeau saisonnier) et **Franc** (angles vifs, ombres franches, menu ambre).

Écarts à trancher : **Franc** contredit la charte (formes arrondies, pas d'ombres fortes) ; Manrope n'est pas embarquée dans la maquette (repli Avenir Next / Segoe UI) ; le logo du menu est un croquis provisoire (maison dans un cercle dégradé, sans feuille), le dessin officiel reste à produire ; la signature anglaise « Take care of your home. » est une proposition, la charte ne la définit pas.

## Accessibilité (PRD §10)

Contraste ≥ 4,5:1, focus visible, champs étiquetés, statut jamais par la couleur seule, langue déclarée (`lang`), menu étiqueté, navigation au clavier. Non vérifié : lecteur d'écran, zoom 200 %, thème sombre.

## Limites

Maquette basse fidélité : données fictives, pas de vue Mois/Saisons détaillée, ni gestion d'erreurs, ni écrans de composants, d'export ou de sauvegarde (cartes ultérieures). Les textes EN sont à relire (DOM-010).