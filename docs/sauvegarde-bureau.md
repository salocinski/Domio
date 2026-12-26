# Sauvegarde bureau : écarts par rapport à l'ADR 0001 (DOM-069)

Mise en œuvre de l'archive `.domio` pour l'application Tauri. Le format et le modèle de menace de
l'[ADR 0001](adr/0001-sauvegarde-et-restauration.md) sont conservés ; l'ADR a été révisé pour le bureau par DOM-079 (§0 de l'ADR). Écarts volontaires :

| ADR 0001 (mobile) | Mise en œuvre bureau | Raison |
|---|---|---|
| Sélecteur de documents mobile (SAF, feuille de partage) | boîte de dialogue Windows ouverte **côté Rust** (`tauri-plugin-dialog`) | le chemin choisi ne transite jamais par la fenêtre |
| Rappel par notification locale | bandeau dans l'application à l'ouverture (« Plus tard » reporte d'un jour) | pas de mode `--notify` ni de consentement Telegram à ce jour ; le rappel Telegram reste à faire avec ces cartes |
| Index JSON, bascule en JSONL au-delà de 5 Mio | **toujours JSONL** (une entité par ligne), puis les fichiers dans l'ordre de l'index | demande de la carte ; lecture en flux sans seuil |
| `nonce` en base64 | hexadécimal | évite une dépendance |
| `offset` des blobs dans l'index | ordre séquentiel (taille + empreinte) | lecture séquentielle suffisante |
| Temporaire dans le cache | `sauvegarde-tmp/` du dossier de données, purgé au démarrage ; remise par copie en `.partiel` puis renommage | aucun fichier partiel remis |
| Export de sécurité dans `documents/` | dossier Documents de l'utilisateur, `pre-restore-AAAAMMJJ-HHMM.domio` | idem |
| Vérification de l'espace disque avant écriture | non faite : une erreur d'écriture annule l'export et supprime les temporaires | pas d'API standard ; à ajouter si les archives deviennent volumineuses |
| Migration d'une archive plus ancienne | colonnes absentes = valeurs par défaut ; aucune transformation | une seule migration existe (ADR 0005 §4) ; à compléter avec la 2e migration |

## Contenu exporté

Tables de l'ADR 0005 §3.2 (dont interventions, commentaires et photos d'intervention, DOM-121) et fichiers des photos
et documents (adressés par SHA-256, dédupliqués). Toute nouvelle table doit être ajoutée à `TABLES` (`archive.rs`) ou
explicitement exclue : un test le vérifie. **Exclus** : la corbeille (locale, ses fichiers sont conservés à la restauration), le
catalogue (reconstruit par l'application) et les réglages propres au poste dans `preference`
(`telegram*`, `derniere_sauvegarde`, `rappel_report_jusqua`, `device_id`) : le jeton et la conversation Telegram ne
quittent jamais le Gestionnaire d'informations d'identification (ADR 0004 §4, ADR 0008) et ne sont pas écrasés à la restauration.

## Restauration

Validation complète sans effet sur les données (déchiffrement bloc par bloc, `index_sha256`, empreinte de
chaque photo, compteurs, schéma ≤ schéma local), confirmation, export de sécurité, puis remplacement
en une transaction. Les photos sont copiées à côté de leur destination avant la validation de la
transaction puis renommées. Une archive dont le catalogue n'existe pas sur ce poste (clé étrangère) est refusée,
données intactes.

## Limites

- Un échec **après** la validation de la transaction (renommage d'une photo) laisse une restauration incomplète :
  l'export de sécurité sert alors de reprise manuelle.
- La clé de chiffrement est embarquée et n'est pas secrète (ADR 0001 §7) : protection contre l'ouverture accidentelle seulement.
- Les photos doivent se trouver sous le dossier de données (chemins relatifs, ADR 0005) ; un chemin absolu ou remontant est refusé.
