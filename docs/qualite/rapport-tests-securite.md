# Rapport de tests fonctionnels et de sécurité (DOM-059)

- **Carte** : DOM-059 · **Sources** : PRD §7.3, §12, §14 ; amendement v0.3 ; ADR 0004, 0005, 0008
- **Périmètre** : application de bureau Tauri, sans compte, sans backend (amendement v0.3). Les critères du PRD §12 sont lus à travers v0.2 et v0.3.
- **Méthode** : chaque critère est relié à des tests automatisés existants (Rust `cargo test`, TypeScript `vitest`). Deux tests ont été ajoutés pour les trous constatés (§3).

## 1. Les 14 critères de validation du MVP (PRD §12)

| # | Critère | Statut v0.3 | Preuves |
|---|---|---|---|
| 1 | Créer un compte | **Suspendu** (pas de compte, amendement v0.3) | sans objet ; le « compte » est le profil Windows (ADR 0008 §1) |
| 2 | Créer plusieurs propriétés | Testé | `propriete::creation_modification_suppression`, `la_synthese_consolide_chaque_propriete` ; `Proprietes.test.tsx`, `TableauDeBord.test.tsx` |
| 3 | Configurer progressivement une propriété | Testé | `composant::*`, `propriete_info` ; `Composants.test.tsx`, `InfosComplementaires.test.tsx`, `Onboarding.test.tsx`, `EtapesConfig.test.tsx` |
| 4 | Calendrier cohérent généré par le moteur | Testé | `moteur::*`, `moteur_filtre`, `moteur_niveau`, `catalogue::le_catalogue_initial_a_65_taches…` ; `Planificateur.test.tsx` |
| 5 | Guides en français et en anglais | Testé | `guide::la_fiche_porte_toutes_les_rubriques_dans_la_langue_demandee`, `catalogue::chaque_fiche…` ; `Guides.test.tsx`, `i18n.test.tsx` |
| 6 | Réaliser une intervention et documenter | Testé | `intervention::*`, `suivi::*`, `document::*` ; `Interventions.test.tsx`, `SuiviIntervention.test.tsx`, `DocumentsGarantie.test.tsx` |
| 7 | Consulter l'historique | Testé | `suivi::historique_*` ; `Historique.test.tsx` |
| 8 | Fonctionnement sans connexion | Testé | base locale, aucun appel réseau hors Telegram ; `suivi::les_ecritures_hors_connexion_survivent_a_la_fermeture` |
| 9 | Synchronisation des modifications hors connexion | **Remplacé** (synchronisation abandonnée, ADR 0001) par l'export/restauration `.domio` | `archive::aller_retour_sur_un_autre_poste`, `grosse_charge_sur_plusieurs_blocs` ; `Sauvegarde.test.tsx` |
| 10 | Conflits sans perte silencieuse | **Sans objet** sans synchronisation ; équivalent : une restauration refusée ne touche à rien | `archive::un_import_refuse_laisse_les_donnees_intactes`, `les_archives_invalides_sont_refusees`, `une_photo_modifiee_ou_absente_interrompt_l_export_sans_rien_laisser` |
| 11 | Notifications fonctionnelles | Testé (Telegram, critère v0.3 « lie son bot, teste l'envoi, reçoit le récapitulatif ») | `notification::*`, `telegram::*` ; `Parametres.test.tsx`, `OnboardingTelegram.test.tsx`, `Preferences.test.tsx` |
| 12 | Abonnements | **Différé** (hors MVP, amendement v0.3) | sans objet |
| 13 | Faire évoluer le catalogue sans nouvelle version | **Remplacé** par le catalogue embarqué (import idempotent, version fixée) | `catalogue::l_import_embarque_est_idempotent_et_fixe_la_version`, `republier_met_a_jour_sans_dupliquer` |
| 14 | Isolation des données entre utilisateurs | Testé (profil Windows + propriétés) | voir §2 |

Bilan : 11 critères couverts (2 à 8, 11, 14, plus 9, 10 et 13 sous leur forme remplacée en v0.3) ; 3 sans objet au MVP de bureau (1 et 12 suspendus ou différés, 10 dans sa forme d'origine).

## 2. Sécurité (PRD §7.3, ADR 0008)

| Exigence | Résultat | Preuve |
|---|---|---|
| Chiffrement de la base locale | Conforme | `db::la_base_est_chiffree_et_refuse_une_mauvaise_cle`, `lib::sqlcipher_est_embarque` |
| Rien de lisible sur disque (base et WAL) | Conforme | `db::les_donnees_sont_introuvables_en_clair_et_isolees_par_cle` |
| Isolation des comptes (profils Windows : dossier + clé propres) | Conforme | même test : une clé n'ouvre que sa base, aucune fuite croisée |
| Isolation des propriétés | Conforme | `db::les_contraintes_du_schema_sont_actives`, **`propriete::la_suppression_d_une_propriete_n_atteint_pas_les_autres`** (ajouté) |
| Aucun secret en base | Conforme | **`db::aucun_secret_n_est_stocke_en_base`** (ajouté) ; jeton dans le trousseau (`secrets.rs`) |
| Jeton absent des erreurs, des journaux et de la page | Conforme | `telegram::jeton_refuse_donne_une_erreur_sans_le_jeton` ; `OnboardingTelegram.test.tsx` (« n'apparaît jamais dans la page ») ; `journal.rs` (codes fixes) |
| Communications chiffrées | Conforme | seul appel réseau : `https://api.telegram.org` ; CSP du webview sans accès réseau (`tauri.conf.json`) |
| Fichiers : chemins dangereux, taille, type, quotas | Conforme | `archive::les_chemins_dangereux_sont_refuses`, `document::types_taille_et_composant_sont_controles`, `les_quotas_de_stockage_sont_respectes` |
| Archive : intégrité et rejet des archives modifiées | Conforme | `archive::les_archives_invalides_sont_refusees` |
| Migrations sûres | Conforme | `db::une_migration_en_echec_est_annulee_apres_sauvegarde`, `une_base_plus_recente_est_refusee` |
| Consentement Telegram par défaut désactivé | Conforme | `Preferences.test.tsx` (« l'envoi est désactivé par défaut ») |

## 3. Loi 25 : constats

- Minimisation et localité : aucune donnée hors du PC, sauf Telegram, limité au titre de tâche, à l'échéance et au nom court de la propriété ; consentement explicite préalable (ADR 0008 §2).
- **Limites connues et à traiter hors de cette carte** (déjà inscrites à l'ADR 0008 §3 et §5) :
  1. Fonction « Effacer mes données », écran de consentement et politique de confidentialité : non livrés.
  2. Telegram : hors Canada, sans chiffrement de bout en bout (risque accepté et divulgué).
  3. L'archive `.domio` protège d'une ouverture accidentelle, pas d'un tiers (clé embarquée, ADR 0001 §7).
  4. Un logiciel tournant sous le même profil Windows peut lire le trousseau ; pas de verrouillage applicatif.
  5. Le chiffrement disque (BitLocker) dépend de l'utilisateur.
- Aucun défaut bloquant constaté sur le périmètre testé.

## 4. Exécution

- `vitest run` : 22 fichiers, 83 tests réussis.
- `cargo test` : 99 tests réussis (dont les 2 ajoutés). Sous Windows, mettre Strawberry Perl en tête du `PATH` : le Perl de Git Bash ne sait pas construire OpenSSL vendored.
