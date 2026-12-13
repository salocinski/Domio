# ADR 0001 — Sauvegarde et restauration de l'archive Domio

- **Statut** : accepté, **révisé le 2026-12-13 pour le bureau Windows** (DOM-079, voir §0)
- **Date** : 2026-12-01
- **Portée** : application bureau Windows (Tauri 2), données locales (initialement mobile)
- **Cartes** : DOM-067 (amendement PRD), DOM-068 (version initiale), DOM-069 (mise en œuvre bureau), DOM-079 (révision)
- **Remplace** : EPIC-10 « synchronisation bidirectionnelle » du PRD v0.1

## 0. Révision DOM-079 : pivot bureau Windows

L'[ADR 0004](0004-pivot-bureau-telegram.md) et le [PRD v0.3](../prd/amendement-v0.3.md) remplacent
l'application mobile par une application **bureau Windows** (Tauri 2) à un seul utilisateur, sans
compte ni serveur. Le **principe** de cet ADR est conservé : archive `.domio` chiffrée, contrôlée en
intégrité, export à la demande, restauration par remplacement. Ce qui change :

| Sujet | Version mobile (2026-12-01) | Version bureau (en vigueur) |
|---|---|---|
| Sélecteur de destination | SAF Android, feuille de partage iOS | boîte de dialogue Windows ouverte **côté Rust** (`tauri-plugin-dialog`) ; le chemin ne transite jamais par la fenêtre |
| Clé de la base | trousseau du système mobile | Gestionnaire d'informations d'identification Windows (ADR 0004) |
| Rappel de cadence | notification locale | bandeau dans l'application à l'ouverture ; rappel Telegram à venir avec le mode `--notify` |
| Index de la charge utile | JSON, bascule en JSONL au-delà de 5 Mio | **toujours JSONL**, fichiers à la suite dans l'ordre de l'index |
| Nonce de base (en-tête) | base64 | hexadécimal |
| `offset` des blobs | explicite dans l'index | ordre séquentiel (taille + empreinte) |
| Temporaires | cache de l'application | `sauvegarde-tmp/` du dossier de données, purgé au démarrage ; remise par copie en `.partiel` puis renommage |
| Export de sécurité | `documents/` mobile | dossier Documents de l'utilisateur |
| Contenu exclu | n/a | catalogue (reconstruit) et réglages propres au poste (`telegram*`, `derniere_sauvegarde`, `rappel_report_jusqua`, `device_id`) ; le jeton Telegram n'entre jamais dans l'archive |
| Espace disque | vérifié avant écriture | non vérifié : une erreur d'écriture annule l'export et supprime les temporaires |
| Multi-appareil | transfert d'usage vers un second téléphone | transfert vers un autre poste Windows ; un seul poste actif |

Le détail de la mise en œuvre et ses limites figurent dans [sauvegarde-bureau.md](../sauvegarde-bureau.md).
Les sections suivantes sont mises à jour ; les écarts de format sont repris au §4.

## 1. Contexte

Domio est une application **de bureau Windows seule**, dont toutes les données métier vivent
sur le poste :

- la base locale est chiffrée par SQLCipher, avec une clé conservée dans le
  Gestionnaire d'informations d'identification Windows ;
- aucune donnée métier n'est envoyée à un serveur ; il n'y a ni compte ni
  abonnement (ADR 0004). Seul le bot Telegram reçoit des messages sobres, sans
  rapport avec l'archive.

Ce choix supprime la synchronisation bidirectionnelle, mais crée deux besoins
que le PRD traite aujourd'hui sous EPIC-10 :

1. **Restauration** — retrouver ses données sur un nouveau poste, ou après
   réinstallation de Windows ;
2. **Sauvegarde** — se prémunir d'une perte ou d'une corruption du poste.

La base locale ne peut pas servir de sauvegarde : elle est chiffrée avec une clé
liée au poste et à la session Windows et reste illisible ailleurs. Il faut donc produire un
**export logique**, autonome et portable.

## 2. Décision

1. La sauvegarde est un **export à la demande**, déclenché par l'utilisateur et
   rappelé à une cadence qu'il choisit (7, 14 ou 30 jours, ou jamais) par un
   bandeau dans l'application.
2. Le fichier est produit dans un **conteneur unique** `.domio`, versionné,
   chiffré et contrôlé en intégrité.
3. La destination est choisie à chaque export via la **boîte de dialogue
   Windows** (ouverte côté Rust) : disque local, disque externe, dossier
   synchronisé OneDrive ou Drive. Aucun OAuth, aucune API de fournisseur,
   aucun secret cloud détenu par l'application.
4. Le chiffrement repose sur une **clé embarquée** dans l'application, avec un
   nonce aléatoire par fichier. Aucune phrase secrète, aucune clé de
   récupération : le niveau visé est la **protection contre la lecture
   accidentelle**, pas la confidentialité face à un attaquant déterminé.
5. La restauration **remplace** les données locales. Elle n'effectue jamais de
   fusion et produit systématiquement un export de sécurité avant d'écrire.

## 3. Ce que la sauvegarde est, et n'est pas

| Elle est | Elle n'est pas |
|---|---|
| une copie complète, portable, restaurable sur un autre appareil | une synchronisation entre appareils |
| un filet contre la perte, la casse et la réinstallation | un service de sauvegarde automatique en arrière-plan |
| une opération visible, avec progression et état | un dépôt silencieux dont l'échec passerait inaperçu |
| une opération à la demande, répétée à la cadence choisie | une garantie de continuité multi-appareil |

Un seul poste est actif à la fois. L'utilisateur qui restaure une archive sur
un second poste **transfère** son usage ; l'ancien poste conserve son état
local et devient obsolète.

## 4. Format de l'archive

Extension `.domio`, nom suggéré `domio-AAAA-MM-JJ-HHmm.domio`, type MIME
`application/octet-stream`. Les écarts de la mise en œuvre bureau (JSONL, nonce
hexadécimal, ordre séquentiel des blobs) sont listés au §0 ; le reste de ce
paragraphe décrit le format de référence.

### 4.1 Conteneur

```
offset  taille  contenu
0       4       "DMOB"                      (magie ASCII)
4       1       format_version = 1          (uint8)
5       4       header_len N                (uint32 LE)
9       N       header JSON (UTF-8, clair)
9+N     M       charge utile scellée        (blocs chiffrés + étiquettes)
```

La charge utile est chiffrée **par blocs de 1 Mio** (voir 4.4) : sa taille
ciphertext vaut `payload_bytes + 16 × nb_blocs`.

### 4.2 En-tête

L'en-tête est en clair : il ne doit contenir **aucune donnée personnelle**
(pas de nom, pas d'adresse, pas de nom de fichier photo).

```json
{
  "format": "domio-backup",
  "format_version": 1,
  "app_version": "1.0.0",
  "schema_version": 14,
  "device_id": "0193f2a4-…",
  "created_at": "2026-12-01T20:15:00Z",
  "counts": { "property": 2, "component": 7, "occurrence": 41, "record": 12 },
  "photos": 23,
  "payload_bytes": 184320000,
  "index_sha256": "9f2c…",
  "cipher": "xchacha20-poly1305",
  "key_id": "v1",
  "chunk_size": 1048576,
  "nonce": "base64:24 octets",
  "compression": "none"
}
```

- `schema_version` : numéro de migration de la base, entier.
- `index_sha256` : empreinte de l'index en clair, connue avant le chiffrement.
- `key_id` : permet une rotation ultérieure de la clé sans rendre les anciennes
  archives illisibles.
- `device_id` : identifie l'appareil **source** ; il n'est jamais adopté lors
  d'une restauration.
- `counts` : sert d'attente de contrôle après import (un écart est une erreur
  bloquante).

L'authentification couvre l'en-tête : il est passé comme données associées
(AAD) au chiffrement, avec le préfixe de 9 octets. Toute modification de
l'en-tête invalide la charge utile.

### 4.3 Charge utile (avant chiffrement)

```
[4]        index_len (uint32 LE)
[index_len] index JSON (UTF-8)
[reste]     blobs photos concaténés
```

```json
{
  "entities": [
    { "type": "property", "id": "…", "data": { } },
    { "type": "record",   "id": "…", "data": { } }
  ],
  "blobs": [
    { "sha256": "…", "offset": 0, "size": 184320, "mime": "image/jpeg",
      "ref": "record:0193f2a4", "kind": "before" }
  ]
}
```

- L'**index** contient les entités et la table des photos. *Bureau : toujours
  JSONL, une entité par ligne, sans seuil.*
- Les **blobs** sont adressés par contenu : une photo identique n'est stockée
  qu'une fois, même référencée par deux enregistrements.
- Les `offset` sont exprimés en octets **clair** ; le lecteur applique
  `offset_chiffré = offset + 16 × ⌊offset / chunk_size⌋`.

### 4.4 Chiffrement

- Algorithme : **XChaCha20-Poly1305**, nonce de 24 octets, étiquette de 16 octets.
- Clé : 32 octets, constante de l'application (`key_id = "v1"`). Elle n'est
  **pas** secrète : elle se récupère en extrayant le binaire. C'est un choix
  assumé (voir §7).
- Découpage : la charge utile est scindée en blocs de 1 Mio, chacun scellé
  séparément. Le nonce du bloc `i` est le nonce de base dont les 8 derniers
  octets portent le compteur `i` (uint64). Le nonce de base est **tiré au
  hasard pour chaque fichier** et ne doit jamais être réutilisé.
- Cette structure autorise l'écriture et la lecture en flux, sans charger
  l'archive en mémoire — indispensable dès qu'un compte contient des photos.

### 4.5 Validation à la lecture

Dans cet ordre, et sans écrire quoi que ce soit avant la fin :

1. magie et `format_version` ;
2. en-tête JSON parsible et champs obligatoires présents ;
3. `schema_version` inférieur ou égal au schéma de l'application ;
4. déchiffrement du premier bloc (échec ⇒ archive corrompue ou étrangère) ;
5. `index_sha256` recalculé et comparé ;
6. empreinte de chaque blob comparée à son `sha256` ;
7. `counts` comparés au nombre d'entités effectivement importées.

## 5. Export

### 5.1 Déclenchement et cadence

- Cadence stockée dans les préférences : `0` (jamais), `7`, `14` ou `30` jours.
- Échéance = `dernière_réussite + cadence` ; le compteur est réinitialisé après un
  export réussi, jamais après un échec ou une annulation.
- À l'ouverture, si l'échéance est passée, un **bandeau non bloquant** propose
  l'export ; « Plus tard » reporte le rappel d'un jour.
- shortcut: pas de rappel hors de l'application ; à ajouter via le mode
  `--notify` Telegram (ADR 0004 §3) une fois le consentement en place.
- Le tableau de bord affiche « dernière sauvegarde : il y a N jours ».

### 5.2 Destination

- **Windows** : boîte de dialogue « Enregistrer sous » ouverte côté Rust
  (`tauri-plugin-dialog`). L'utilisateur choisit la destination à chaque export ;
  rien n'est mémorisé.
- Aucune intégration OAuth, aucun jeton cloud, aucun identifiant Google ou
  Microsoft détenu par l'application.

### 5.3 Progression et annulation

- `payload_bytes` est calculé avant l'écriture (entités + photos dédupliquées) :
  la barre de progression reflète les **octets réellement écrits**.
- Écriture dans un fichier temporaire de `sauvegarde-tmp/`, puis copie vers la
  destination en `.partiel` et renommage. Le temporaire est supprimé dans tous
  les cas : succès, annulation, erreur.
- shortcut: espace disque non vérifié avant l'écriture (pas d'API standard) ;
  une erreur d'écriture annule l'export et supprime les temporaires. À ajouter
  (archive + marge de 10 %) si les archives deviennent volumineuses.
- Un temporaire laissé par un arrêt brutal est purgé au démarrage suivant.
- Aucun fichier partiel n'est jamais présenté à l'utilisateur.

## 6. Restauration

1. Sélection du fichier via la boîte de dialogue Windows.
2. Validation complète (§4.5) — aucun effet de bord tant qu'elle n'a pas abouti.
3. Confirmation explicite, avec la date de l'archive et son nombre d'entités.
4. **Export de sécurité automatique** de l'état local vers
   `pre-restore-AAAAMMJJ-HHMM.domio` dans le dossier Documents de l'utilisateur, même format, même clé.
5. Remplacement : import des entités dans une transaction, photos copiées à côté
   de leur destination puis renommées, vérification des `counts`.
6. En cas d'échec avant la validation de la transaction : état local intact,
   erreur signalée. shortcut: un échec **après** la validation (renommage d'une
   photo) laisse une restauration incomplète ; l'export de sécurité sert de
   reprise manuelle. À automatiser si le cas se présente.
7. Le `device_id` local est conservé ; celui de l'archive n'est jamais adopté,
   non plus que les réglages propres au poste (Telegram, rappel).
8. Une archive dont le catalogue référence des éléments absents de ce poste
   (clé étrangère) est refusée, données intactes.

**Aucune fusion.** Restaurer une archive ancienne perd les travaux postérieurs :
c'est assumé, affiché dans la confirmation, et rendu réversible par l'étape 4.

## 7. Sécurité et conformité

### 7.1 Modèle de menace

| Menace | Couverte ? | Par quoi |
|---|---|---|
| Poste volé ou perdu | oui | chiffrement du disque (BitLocker, si activé) + SQLCipher |
| Fichier rangé dans un dossier partagé | oui | chiffrement du conteneur |
| Fichier ouvert par erreur par un tiers | oui | chiffrement du conteneur |
| Archive tronquée ou corrompue | oui | étiquettes AEAD, `index_sha256`, empreintes des blobs |
| Archive d'un schéma plus récent | oui | refus explicite |
| Attaquant déterminé avec le binaire | **non** | — (clé extraite du binaire) |
| Perte du poste sans sauvegarde | **non** | rappels et cadence, responsabilité utilisateur |

### 7.2 Estimation de sensibilité (Loi 25)

Les données exportées (adresse, caractéristiques du logement, photos
d'intérieur, historique d'entretien et d'absence) constituent des renseignements
personnels. Leur sensibilité est estimée **faible à modérée**.

Mesures retenues, proportionnées à cette estimation :

- aucune copie serveur : l'archive ne quitte jamais la main de l'utilisateur ;
- accès restreint par le fournisseur de stockage choisi ;
- contrôle d'intégrité systématique ;
- **limite documentée** : le chiffrement protège d'une ouverture accidentelle,
  pas d'un attaquant disposant du binaire.

Cette estimation et ses limites sont consignées ici pour répondre, le cas
échéant, à une question de traçabilité.

## 8. Alternatives écartées

| Alternative | Motif du rejet |
|---|---|
| Phrase secrète + clé de récupération | taxe d'usage et risque de perte définitive pour un gain jugé disproportionné |
| Clé dérivée du mot de passe du compte (Argon2id) | inapplicable aux connexions Apple et Google : deux mondes à supporter |
| Chiffrer plusieurs fois de suite | aucun gain : la sécurité vient de la clé, pas du nombre de passes |
| Copie du fichier SQLite | illisible ailleurs : clé liée au poste |
| Synchronisation par segments (manifeste, dépôt continu) | réintroduit conflits, fusion et verrou d'appareil pour un besoin non exprimé |
| Dépôt silencieux en arrière-plan | aucun déclencheur fiable à la fermeture ; échec invisible |
| Intégration Google Drive / OneDrive par API | OAuth, scopes, révision de compte, dépendance à deux fournisseurs |
| Chiffrement de bout en bout avec relais serveur | contredit la contrainte « aucune donnée hors de l'appareil » |

## 9. Conséquences

**Positives**

- Aucun serveur de données, aucun coût d'hébergement, aucune surface d'attaque
  distante.
- Restauration réelle sur un nouvel appareil, sans dépendance à un fournisseur.
- Format autonome, lisible et vérifiable, sans bibliothèque native.

**Négatives**

- Pas de compression en v1 : une photothèque volumineuse produit des archives
  lourdes (les photos ne se compressent pas utilement).
- La destination est à rechoisir à chaque export.
- Une restauration remplace l'état local : la sécurité repose sur l'export
  préalable.
- Les photos ne sont pas chiffrées au niveau de l'application, seulement
  protégées par les droits du dossier de données et le chiffrement du disque. Acceptable au regard
  du niveau de sensibilité retenu, à réexaminer si des pièces jointes plus
  sensibles apparaissent (factures, documents d'assurance).

## 10. Points ouverts

1. **Mise à jour du catalogue** : bundle embarqué uniquement (release), ou pack
   signé téléchargeable. Décision portée par DOM-067 ; le catalogue est exclu de
   l'archive dans tous les cas.
2. **Compression** : à évaluer si les archives dépassent régulièrement 200 Mio.
3. **Phrase secrète optionnelle** : envisageable en v1.1 pour les utilisateurs
   qui la demandent, sans changer le format (`key_id` dédié).
4. **Quota de photos** : à reconsidérer sans abonnement (ADR 0004) ; non requis à ce jour.
5. **Rétention** : l'application ne gère pas les archives déposées ; aucune
   rotation automatique n'est possible.
6. **Migration d'une archive plus ancienne** : colonnes absentes = valeurs par
   défaut, sans transformation (une seule migration existe, ADR 0005 §4) ; à
   compléter avec la 2e migration.

## 11. Plan de tests

- en-tête tronqué, magie absente, `header_len` incohérent ;
- charge utile tronquée au milieu d'un bloc ;
- en-tête modifié après coup (AAD) ;
- archive d'un `schema_version` supérieur ;
- empreinte d'un blob altérée ;
- export annulé dans la boîte de dialogue : aucun temporaire résiduel ;
- arrêt brutal en cours d'écriture, puis démarrage : purge du temporaire ;
- export de 500 photos : mémoire stable, progression monotone ;
- restauration sur installation neuve, avec photos ;
- archive dont le catalogue est inconnu du poste : refus, données intactes ;
- jeton Telegram absent de l'archive et conservé après restauration ;
- restauration d'une archive ancienne : export de sécurité présent et
  fonctionnel ;
- restauration en échec : état local identique à l'état d'origine.

## 12. Références

- PRD v0.1 : §7.3 (sécurité), §8.2 (stockage), §11 (qualité), §12 (validation) ;
  EPIC-10 (remplacé), EPIC-12 (catalogue) ; [amendement v0.3](../prd/amendement-v0.3.md).
- [ADR 0004](0004-pivot-bureau-telegram.md) (pivot bureau), [ADR 0005](0005-schema-base-locale.md)
  (schéma), [ADR 0008](0008-securite-et-loi-25.md).
- [sauvegarde-bureau.md](../sauvegarde-bureau.md) : mise en œuvre et limites.
- Cartes : DOM-001 (stack), DOM-067 (amendement PRD), DOM-068 (décision initiale),
  DOM-069 (mise en œuvre bureau), DOM-079 (révision).
