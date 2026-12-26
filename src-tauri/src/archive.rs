//! Archive `.domio` : export chiffré, validation et restauration (ADR 0001, adaptée au bureau, DOM-069).
//!
//! Conteneur : "DMOB" | version (1 octet) | longueur d'en-tête (u32 LE) | en-tête JSON | blocs scellés.
//! La charge utile (index JSONL puis fichiers adressés par SHA-256) est scellée par blocs de 1 Mio
//! (XChaCha20-Poly1305) ; l'en-tête sert de données associées : le modifier invalide tous les blocs.
//! La clé est embarquée et NON secrète : protection contre l'ouverture accidentelle seulement (ADR 0001 §7).

use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use rusqlite::{Connection, types::Value as Sql, types::ValueRef};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

const MAGIE: &[u8; 4] = b"DMOB";
const FORMAT_VERSION: u8 = 1;
const TAILLE_BLOC: usize = 1 << 20;
const ETIQUETTE: usize = 16;
const MAX_EN_TETE: usize = 1 << 20;
const MAX_INDEX: u64 = 256 << 20;
const CLE: [u8; 32] = [
    0x49, 0x02, 0xdc, 0x41, 0x5e, 0x8d, 0xcc, 0xc1, 0xd5, 0xe5, 0xf3, 0x4b, 0x66, 0x58, 0x9e, 0x2d,
    0x31, 0xcd, 0xcd, 0x5f, 0xbd, 0x75, 0x7d, 0x45, 0xb3, 0xe6, 0xe3, 0x62, 0x4e, 0x5b, 0xb3, 0x78,
];

pub const DOSSIER_EXPORT: &str = "sauvegarde-tmp";
pub const DOSSIER_RESTAURATION: &str = "restauration-tmp";

/// Tables exportées (ADR 0005 §3.2) et filtre des lignes. Le catalogue est exclu (reconstruit par
/// l'application). Les réglages propres à ce PC (secrets Telegram, état de la sauvegarde, identifiant
/// d'appareil) restent locaux : ils ne sont ni exportés ni écrasés à la restauration.
const TABLES: [(&str, &str); 16] = [
    (
        "preference",
        "WHERE cle NOT LIKE 'telegram%' AND cle NOT IN ('derniere_sauvegarde','rappel_report_jusqua','device_id')",
    ),
    ("propriete", ""),
    ("propriete_info", ""),
    ("composant", ""),
    ("composant_garantie", ""),
    ("composant_document", ""),
    // Tâches personnelles seulement (DOM-115) : le catalogue reste hors de l'archive.
    ("tache", "WHERE propriete_id IS NOT NULL"),
    (
        "tache_traduction",
        "WHERE tache_id IN (SELECT id FROM tache WHERE propriete_id IS NOT NULL)",
    ),
    ("occurrence", ""),
    ("realisation", ""),
    ("photo", ""),
    ("frequence_personnalisee", ""),
    ("tache_masquee", ""),
    ("intervention", ""),
    ("intervention_commentaire", ""),
    ("intervention_photo", ""),
];

/// Tables absentes des archives plus anciennes (la 0.4.0 n'en a aucune).
const AJOUTEES_APRES_COUP: [&str; 7] = [
    "tache",
    "tache_traduction",
    "frequence_personnalisee",
    "tache_masquee",
    "intervention",
    "intervention_commentaire",
    "intervention_photo",
];

/// Tables dont chaque ligne désigne un fichier (chemin, sha256, taille) à emporter.
const TABLES_FICHIERS: [&str; 3] = ["composant_document", "intervention_photo", "photo"];

/// Avancement partagé avec l'interface (octets de charge utile) et demande d'annulation.
#[derive(Default)]
pub struct Suivi {
    pub total: AtomicU64,
    pub fait: AtomicU64,
    pub annule: AtomicBool,
}

impl Suivi {
    /// Début d'une opération de l'utilisateur : remet tout à zéro, annulation comprise.
    pub fn demarrer(&self, total: u64) {
        self.annule.store(false, Relaxed);
        self.fixer_total(total);
    }
    /// Total connu en cours de route (taille de la charge utile) : une annulation déjà demandée est gardée.
    fn fixer_total(&self, total: u64) {
        self.total.store(total, Relaxed);
        self.fait.store(0, Relaxed);
    }
    fn verifier(&self) -> io::Result<()> {
        if self.annule.load(Relaxed) {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum Echec {
    Annule,
    Message(String),
}

impl Echec {
    fn msg(s: &str) -> Self {
        Echec::Message(s.to_string())
    }
    pub fn texte(&self) -> String {
        match self {
            Echec::Annule => "Opération annulée.".into(),
            Echec::Message(m) => m.clone(),
        }
    }
}

impl From<io::Error> for Echec {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::Interrupted => Echec::Annule,
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => {
                Echec::msg("Archive corrompue ou tronquée.")
            }
            _ => Echec::msg("Lecture ou écriture du fichier impossible."),
        }
    }
}

impl From<rusqlite::Error> for Echec {
    fn from(_: rusqlite::Error) -> Self {
        Echec::msg("Opération sur la base locale impossible.")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct EnTete {
    pub format: String,
    pub format_version: u32,
    pub app_version: String,
    pub schema_version: i64,
    pub catalogue_version: String,
    pub device_id: String,
    pub created_at: String,
    pub counts: BTreeMap<String, u64>,
    pub photos: u64,
    pub payload_bytes: u64,
    pub index_sha256: String,
    pub cipher: String,
    pub key_id: String,
    pub chunk_size: u32,
    /// 24 octets aléatoires par fichier, en hexadécimal (l'ADR 0001 disait base64 : évite une dépendance).
    pub nonce: String,
    pub compression: String,
}

#[derive(Deserialize)]
struct Ligne {
    t: Option<String>,
    d: Option<Map<String, Value>>,
    blob: Option<RefBlob>,
}

#[derive(Deserialize)]
struct RefBlob {
    sha256: String,
    size: u64,
}

pub fn hex(octets: &[u8]) -> String {
    octets.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn sha256_hex(donnees: &[u8]) -> String {
    hex(&Sha256::digest(donnees))
}

fn est_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Chemin relatif sans remontée ni racine : la valeur vient d'un fichier non fiable.
pub fn chemin_sur(c: &str) -> bool {
    !c.is_empty()
        && Path::new(c)
            .components()
            .all(|x| matches!(x, Component::Normal(_)))
}

fn aleatoire<const N: usize>() -> Result<[u8; N], Echec> {
    let mut o = [0u8; N];
    getrandom::fill(&mut o).map_err(|_| Echec::msg("Génération aléatoire impossible."))?;
    Ok(o)
}

fn nonce_bloc(base: &[u8; 24], i: u64) -> XNonce {
    let mut n = *base;
    n[16..].copy_from_slice(&i.to_le_bytes());
    XNonce::from(n)
}

// ---------- Écriture ----------

struct Scelleur<'a, W: Write> {
    sortie: W,
    chiffre: XChaCha20Poly1305,
    nonce: [u8; 24],
    compteur: u64,
    tampon: Vec<u8>,
    aad: &'a [u8],
    suivi: &'a Suivi,
}

impl<W: Write> Scelleur<'_, W> {
    fn ecrire(&mut self, mut donnees: &[u8]) -> Result<(), Echec> {
        while !donnees.is_empty() {
            self.suivi.verifier()?;
            let n = (TAILLE_BLOC - self.tampon.len()).min(donnees.len());
            self.tampon.extend_from_slice(&donnees[..n]);
            donnees = &donnees[n..];
            self.suivi.fait.fetch_add(n as u64, Relaxed);
            if self.tampon.len() == TAILLE_BLOC {
                self.sceller()?;
            }
        }
        Ok(())
    }

    fn sceller(&mut self) -> Result<(), Echec> {
        if self.tampon.is_empty() {
            return Ok(());
        }
        let c = self
            .chiffre
            .encrypt(
                &nonce_bloc(&self.nonce, self.compteur),
                Payload {
                    msg: &self.tampon,
                    aad: self.aad,
                },
            )
            .map_err(|_| Echec::msg("Chiffrement impossible."))?;
        self.sortie.write_all(&c)?;
        self.tampon.clear();
        self.compteur += 1;
        Ok(())
    }
}

struct Index {
    octets: Vec<u8>,
    /// (sha256, taille, chemin relatif) dédupliqués par empreinte, dans l'ordre d'apparition.
    blobs: Vec<(String, u64, String)>,
    comptes: BTreeMap<String, u64>,
}

pub(crate) fn json_de(v: ValueRef) -> Result<Value, Echec> {
    Ok(match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::String(
            String::from_utf8(t.to_vec()).map_err(|_| Echec::msg("Texte non UTF-8 en base."))?,
        ),
        ValueRef::Blob(_) => return Err(Echec::msg("Valeur binaire inattendue en base.")),
    })
}

fn construire_index(conn: &Connection) -> Result<Index, Echec> {
    let mut octets = Vec::new();
    let mut blobs: Vec<(String, u64, String)> = Vec::new();
    let mut vus = HashSet::new();
    let mut comptes = BTreeMap::new();
    for (table, filtre) in TABLES {
        let mut st = conn.prepare(&format!("SELECT * FROM {table} {filtre} ORDER BY 1"))?;
        let noms: Vec<String> = st.column_names().iter().map(|n| n.to_string()).collect();
        let mut lignes = st.query([])?;
        let mut n = 0u64;
        while let Some(l) = lignes.next()? {
            let mut d = Map::new();
            for (i, nom) in noms.iter().enumerate() {
                d.insert(nom.clone(), json_de(l.get_ref(i)?)?);
            }
            if TABLES_FICHIERS.contains(&table) {
                let (sha, taille, chemin) = (
                    d["sha256"].as_str().unwrap_or_default().to_string(),
                    d["taille"].as_u64().unwrap_or(u64::MAX),
                    d["chemin"].as_str().unwrap_or_default().to_string(),
                );
                if !est_sha256(&sha) || !chemin_sur(&chemin) || taille == u64::MAX {
                    return Err(Echec::msg("Enregistrement de photo invalide en base."));
                }
                if vus.insert(sha.clone()) {
                    blobs.push((sha, taille, chemin));
                }
            }
            serde_json::to_writer(&mut octets, &json!({"t": table, "d": d}))
                .map_err(|_| Echec::msg("Sérialisation impossible."))?;
            octets.push(b'\n');
            n += 1;
        }
        comptes.insert(table.to_string(), n);
    }
    for (sha, taille, _) in &blobs {
        serde_json::to_writer(
            &mut octets,
            &json!({"blob": {"sha256": sha, "size": taille}}),
        )
        .map_err(|_| Echec::msg("Sérialisation impossible."))?;
        octets.push(b'\n');
    }
    Ok(Index {
        octets,
        blobs,
        comptes,
    })
}

/// Éléments de l'en-tête qui viennent de l'application (pas de l'index).
pub struct Contexte<'a> {
    pub app_version: &'a str,
    pub schema_version: i64,
    pub catalogue_version: &'a str,
    pub device_id: &'a str,
    pub created_at: &'a str,
}

/// Écrit l'archive complète dans un temporaire du dossier de données, puis la remet à
/// `destination` (copie en `.partiel` puis renommage) : aucun fichier partiel n'est jamais remis.
pub fn exporter(
    conn: &Mutex<Connection>,
    dossier: &Path,
    ctx: &Contexte,
    destination: &Path,
    suivi: &Suivi,
) -> Result<(), Echec> {
    let index = {
        let c = conn
            .lock()
            .map_err(|_| Echec::msg("Base locale indisponible."))?;
        construire_index(&c)?
    };
    let total = 4 + index.octets.len() as u64 + index.blobs.iter().map(|b| b.1).sum::<u64>();
    suivi.fixer_total(total);
    let tmp_dir = dossier.join(DOSSIER_EXPORT);
    std::fs::create_dir_all(&tmp_dir)?;
    let tmp = tmp_dir.join(format!("export-{}.tmp", hex(&aleatoire::<8>()?)));
    let r = ecrire_archive(&tmp, dossier, ctx, &index, total, suivi).and_then(|()| {
        suivi.verifier()?;
        publier(&tmp, destination)
    });
    let _ = std::fs::remove_file(&tmp);
    r
}

fn ecrire_archive(
    tmp: &Path,
    dossier: &Path,
    ctx: &Contexte,
    index: &Index,
    total: u64,
    suivi: &Suivi,
) -> Result<(), Echec> {
    let nonce = aleatoire::<24>()?;
    let en_tete = EnTete {
        format: "domio-backup".into(),
        format_version: FORMAT_VERSION as u32,
        app_version: ctx.app_version.into(),
        schema_version: ctx.schema_version,
        catalogue_version: ctx.catalogue_version.into(),
        device_id: ctx.device_id.into(),
        created_at: ctx.created_at.into(),
        counts: index.comptes.clone(),
        photos: index.blobs.len() as u64,
        payload_bytes: total,
        index_sha256: sha256_hex(&index.octets),
        cipher: "xchacha20-poly1305".into(),
        key_id: "v1".into(),
        chunk_size: TAILLE_BLOC as u32,
        nonce: hex(&nonce),
        compression: "none".into(),
    };
    let json = serde_json::to_vec(&en_tete).map_err(|_| Echec::msg("En-tête non sérialisable."))?;
    let mut prefixe = Vec::with_capacity(9 + json.len());
    prefixe.extend_from_slice(MAGIE);
    prefixe.push(FORMAT_VERSION);
    prefixe.extend_from_slice(&(json.len() as u32).to_le_bytes());
    prefixe.extend_from_slice(&json);

    let mut f = std::io::BufWriter::new(std::fs::File::create(tmp)?);
    f.write_all(&prefixe)?;
    let mut s = Scelleur {
        sortie: &mut f,
        chiffre: XChaCha20Poly1305::new(&CLE.into()),
        nonce,
        compteur: 0,
        tampon: Vec::with_capacity(TAILLE_BLOC),
        aad: &prefixe,
        suivi,
    };
    s.ecrire(&(index.octets.len() as u32).to_le_bytes())?;
    s.ecrire(&index.octets)?;
    let mut buf = vec![0u8; 64 * 1024];
    for (sha, taille, chemin) in &index.blobs {
        let mut src = std::fs::File::open(dossier.join(chemin))
            .map_err(|_| Echec::msg("Photo introuvable : l'export est interrompu."))?;
        let (mut h, mut lu) = (Sha256::new(), 0u64);
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            lu += n as u64;
            if lu > *taille {
                break;
            }
            s.ecrire(&buf[..n])?;
        }
        if lu != *taille || hex(&h.finalize()) != *sha {
            return Err(Echec::msg(
                "Photo modifiée depuis son enregistrement : export interrompu.",
            ));
        }
    }
    s.sceller()?;
    drop(s);
    f.flush()?;
    f.get_ref().sync_all()?;
    Ok(())
}

fn publier(tmp: &Path, destination: &Path) -> Result<(), Echec> {
    let mut nom = destination.as_os_str().to_owned();
    nom.push(".partiel");
    let partiel = PathBuf::from(nom);
    let r = std::fs::copy(tmp, &partiel).and_then(|_| std::fs::rename(&partiel, destination));
    if r.is_err() {
        let _ = std::fs::remove_file(&partiel);
    }
    Ok(r?)
}

/// Supprime les temporaires laissés par un arrêt brutal (à appeler au démarrage).
pub fn purger_temporaires(dossier: &Path) {
    for d in [DOSSIER_EXPORT, DOSSIER_RESTAURATION] {
        let _ = std::fs::remove_dir_all(dossier.join(d));
    }
}

// ---------- Lecture ----------

struct Ouvreur<'a, R: Read> {
    source: R,
    chiffre: XChaCha20Poly1305,
    nonce: [u8; 24],
    compteur: u64,
    aad: Vec<u8>,
    restant: u64,
    tampon: Vec<u8>,
    pos: usize,
    suivi: &'a Suivi,
}

impl<R: Read> Read for Ouvreur<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos == self.tampon.len() {
            if self.restant == 0 {
                return Ok(0);
            }
            self.suivi.verifier()?;
            let n = self.restant.min(TAILLE_BLOC as u64) as usize;
            let mut c = vec![0u8; n + ETIQUETTE];
            self.source.read_exact(&mut c)?;
            self.tampon = self
                .chiffre
                .decrypt(
                    &nonce_bloc(&self.nonce, self.compteur),
                    Payload {
                        msg: &c,
                        aad: &self.aad,
                    },
                )
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
            self.pos = 0;
            self.restant -= n as u64;
            self.compteur += 1;
        }
        let n = buf.len().min(self.tampon.len() - self.pos);
        buf[..n].copy_from_slice(&self.tampon[self.pos..self.pos + n]);
        self.pos += n;
        self.suivi.fait.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}

/// Archive validée de bout en bout, prête à être appliquée. Les fichiers sont dans `staging`.
pub struct Preparee {
    pub en_tete: EnTete,
    entites: Vec<(usize, Map<String, Value>)>,
    staging: PathBuf,
    blobs: HashSet<String>,
}

impl Preparee {
    pub fn nettoyer(&self) {
        let _ = std::fs::remove_dir_all(&self.staging);
    }
}

fn corrompue() -> Echec {
    Echec::msg("Archive corrompue ou tronquée.")
}

/// Valide l'archive (ADR 0001 §4.5) sans toucher aux données locales : les fichiers sont seulement
/// déposés dans un dossier de travail du dossier de données, supprimé en cas d'échec.
pub fn valider(
    chemin: &Path,
    dossier: &Path,
    schema_app: i64,
    suivi: &Suivi,
) -> Result<Preparee, Echec> {
    let staging = dossier
        .join(DOSSIER_RESTAURATION)
        .join(hex(&aleatoire::<8>()?));
    let r = valider_dans(chemin, &staging, schema_app, suivi);
    if r.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    r
}

fn valider_dans(
    chemin: &Path,
    staging: &Path,
    schema_app: i64,
    suivi: &Suivi,
) -> Result<Preparee, Echec> {
    let mut f = std::io::BufReader::new(
        std::fs::File::open(chemin).map_err(|_| Echec::msg("Fichier illisible."))?,
    );
    let mut prefixe = [0u8; 9];
    f.read_exact(&mut prefixe)
        .map_err(|_| Echec::msg("Ce fichier n'est pas une archive Domio."))?;
    if &prefixe[..4] != MAGIE {
        return Err(Echec::msg("Ce fichier n'est pas une archive Domio."));
    }
    if prefixe[4] != FORMAT_VERSION {
        return Err(Echec::msg("Version de format non prise en charge."));
    }
    let longueur = u32::from_le_bytes(prefixe[5..9].try_into().unwrap()) as usize;
    if longueur == 0 || longueur > MAX_EN_TETE {
        return Err(corrompue());
    }
    let mut json = vec![0u8; longueur];
    f.read_exact(&mut json).map_err(|_| corrompue())?;
    let mut en_tete: EnTete =
        serde_json::from_slice(&json).map_err(|_| Echec::msg("En-tête d'archive illisible."))?;
    if en_tete.format != "domio-backup"
        || en_tete.format_version != FORMAT_VERSION as u32
        || en_tete.cipher != "xchacha20-poly1305"
        || en_tete.key_id != "v1"
        || en_tete.chunk_size as usize != TAILLE_BLOC
        || en_tete.compression != "none"
        || en_tete.payload_bytes < 4
        || !est_sha256(&en_tete.index_sha256)
    {
        return Err(Echec::msg("Archive d'un format non pris en charge."));
    }
    if en_tete.schema_version > schema_app {
        return Err(Echec::msg(
            "Archive créée par une version plus récente de Domio : mettez l'application à jour.",
        ));
    }
    let nonce: [u8; 24] = hex_vers_octets(&en_tete.nonce).ok_or_else(corrompue)?;
    let mut aad = prefixe.to_vec();
    aad.extend_from_slice(&json);
    suivi.fixer_total(en_tete.payload_bytes);
    let mut o = Ouvreur {
        source: f,
        chiffre: XChaCha20Poly1305::new(&CLE.into()),
        nonce,
        compteur: 0,
        aad,
        restant: en_tete.payload_bytes,
        tampon: Vec::new(),
        pos: 0,
        suivi,
    };
    let mut n = [0u8; 4];
    o.read_exact(&mut n)?;
    let longueur_index = u32::from_le_bytes(n) as u64;
    if longueur_index > MAX_INDEX || 4 + longueur_index > en_tete.payload_bytes {
        return Err(corrompue());
    }
    let mut index = vec![0u8; longueur_index as usize];
    o.read_exact(&mut index)?;
    if sha256_hex(&index) != en_tete.index_sha256 {
        return Err(corrompue());
    }

    let mut entites = Vec::new();
    let mut refs: Vec<RefBlob> = Vec::new();
    let mut comptes: BTreeMap<String, u64> = TABLES.iter().map(|t| (t.0.to_string(), 0)).collect();
    for ligne in index.split(|&b| b == b'\n').filter(|l| !l.is_empty()) {
        let l: Ligne = serde_json::from_slice(ligne).map_err(|_| corrompue())?;
        match l {
            Ligne {
                t: Some(t),
                d: Some(d),
                blob: None,
            } => {
                let i = TABLES.iter().position(|x| x.0 == t).ok_or_else(corrompue)?;
                *comptes.get_mut(&t).unwrap() += 1;
                entites.push((i, d));
            }
            Ligne {
                t: None,
                d: None,
                blob: Some(b),
            } => {
                if !est_sha256(&b.sha256) {
                    return Err(corrompue());
                }
                refs.push(b);
            }
            _ => return Err(corrompue()),
        }
    }
    // Archive antérieure à une table (DOM-115, DOM-116, DOM-117, DOM-121) : elle y est absente, donc vide.
    for table in AJOUTEES_APRES_COUP {
        en_tete.counts.entry(table.to_string()).or_insert(0);
    }
    if comptes != en_tete.counts {
        return Err(Echec::msg(
            "Les compteurs de l'archive ne correspondent pas à son contenu.",
        ));
    }
    if 4 + longueur_index + refs.iter().map(|b| b.size).sum::<u64>() != en_tete.payload_bytes {
        return Err(corrompue());
    }

    std::fs::create_dir_all(staging)?;
    let mut blobs = HashSet::new();
    let mut buf = vec![0u8; 64 * 1024];
    for b in &refs {
        if !blobs.insert(b.sha256.clone()) {
            return Err(corrompue());
        }
        let mut sortie = std::fs::File::create(staging.join(&b.sha256))?;
        let (mut h, mut reste) = (Sha256::new(), b.size);
        while reste > 0 {
            let k = reste.min(buf.len() as u64) as usize;
            let n = o.read(&mut buf[..k])?;
            if n == 0 {
                return Err(corrompue());
            }
            h.update(&buf[..n]);
            sortie.write_all(&buf[..n])?;
            reste -= n as u64;
        }
        if hex(&h.finalize()) != b.sha256 {
            return Err(Echec::msg("Une photo de l'archive est altérée."));
        }
    }
    // Rien ne doit suivre la charge utile.
    let mut extra = [0u8; 1];
    if o.source.read(&mut extra)? != 0 {
        return Err(corrompue());
    }
    Ok(Preparee {
        en_tete,
        entites,
        staging: staging.to_path_buf(),
        blobs,
    })
}

fn hex_vers_octets<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.is_ascii() {
        return None;
    }
    let mut o = [0u8; N];
    for (i, c) in o.iter_mut().enumerate() {
        *c = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(o)
}

pub(crate) fn valeur_sql(v: &Value) -> Result<Sql, Echec> {
    Ok(match v {
        Value::Null => Sql::Null,
        Value::Bool(b) => Sql::Integer(*b as i64),
        Value::Number(n) => match n.as_i64() {
            Some(i) => Sql::Integer(i),
            None => Sql::Real(n.as_f64().ok_or_else(corrompue)?),
        },
        Value::String(s) => Sql::Text(s.clone()),
        _ => return Err(corrompue()),
    })
}

/// Remplace les données locales par celles de l'archive (jamais de fusion), en une transaction.
/// Les photos sont copiées à côté de leur destination avant la validation de la transaction,
/// puis renommées ; en cas d'échec avant la validation, la base et les fichiers sont inchangés.
pub fn appliquer(conn: &mut Connection, dossier: &Path, p: &Preparee) -> Result<(), Echec> {
    // Colonnes autorisées par table : les noms de l'archive finissent dans du SQL, ils doivent exister.
    let mut colonnes: HashMap<&str, HashSet<String>> = HashMap::new();
    for (t, _) in TABLES {
        let mut st = conn.prepare(&format!("PRAGMA table_info({t})"))?;
        let noms = st
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<Result<_, _>>()?;
        colonnes.insert(t, noms);
    }
    let mut copies: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut nouveaux: HashSet<String> = HashSet::new();
    for (i, d) in &p.entites {
        let table = TABLES[*i].0;
        if d.is_empty() || d.keys().any(|k| !colonnes[table].contains(k)) {
            return Err(Echec::msg("Archive incompatible avec le schéma local."));
        }
        if TABLES_FICHIERS.contains(&table) {
            let chemin = d.get("chemin").and_then(Value::as_str).unwrap_or_default();
            let sha = d.get("sha256").and_then(Value::as_str).unwrap_or_default();
            if !chemin_sur(chemin) || !p.blobs.contains(sha) {
                return Err(corrompue());
            }
            let dest = dossier.join(chemin);
            let mut nom = dest.as_os_str().to_owned();
            nom.push(".restaure");
            // Un même fichier peut servir à plusieurs lignes : une seule copie (et un seul renommage).
            if nouveaux.insert(chemin.to_string()) {
                copies.push((p.staging.join(sha), PathBuf::from(nom)));
            }
        }
    }
    let anciens: Vec<String> = {
        let sql = TABLES_FICHIERS
            .map(|t| format!("SELECT chemin FROM {t}"))
            .join(" UNION ");
        let mut st = conn.prepare(&sql)?;
        st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?
    };

    let nettoyer = |copies: &[(PathBuf, PathBuf)]| {
        for (_, c) in copies {
            let _ = std::fs::remove_file(c);
        }
    };
    for (src, cible) in &copies {
        let r = cible
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::copy(src, cible).map(|_| ()));
        if r.is_err() {
            nettoyer(&copies);
            return Err(Echec::msg("Écriture des photos impossible."));
        }
    }

    let r = (|| -> Result<(), Echec> {
        let tx = conn.transaction()?;
        let (_, filtre_pref) = TABLES[0];
        tx.execute_batch(&format!(
            "DELETE FROM preference {filtre_pref}; DELETE FROM propriete; DELETE FROM frequence_personnalisee;"
        ))?;
        // Archive antérieure à DOM-123 : un réglage sans propriété vaut pour chacune (une tâche personnelle : la
        // sienne). `ajoutees` corrige le compteur de contrôle.
        let mut ajoutees: i64 = 0;
        for (i, d) in &p.entites {
            if TABLES[*i].0 == "frequence_personnalisee" && !d.contains_key("propriete_id") {
                let champ = |k: &str| valeur_sql(d.get(k).unwrap_or(&Value::Null));
                let n = tx.execute(
                    "INSERT INTO frequence_personnalisee
                       (propriete_id, tache_id, frequence_valeur, frequence_unite, updated_at)
                     SELECT p.id, ?1, ?2, ?3, ?4 FROM propriete p
                     WHERE NOT EXISTS (SELECT 1 FROM tache t WHERE t.id = ?1 AND t.propriete_id <> p.id)",
                    rusqlite::params![
                        champ("tache_id")?,
                        champ("frequence_valeur")?,
                        champ("frequence_unite")?,
                        champ("updated_at")?
                    ],
                )?;
                ajoutees += n as i64 - 1;
                continue;
            }
            let noms: Vec<&String> = d.keys().collect();
            let sql = format!(
                "INSERT INTO {} ({}) VALUES ({})",
                TABLES[*i].0,
                noms.iter()
                    .map(|n| n.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                vec!["?"; noms.len()].join(",")
            );
            let valeurs = noms
                .iter()
                .map(|n| valeur_sql(&d[*n]))
                .collect::<Result<Vec<_>, _>>()?;
            tx.prepare_cached(&sql)?
                .execute(rusqlite::params_from_iter(valeurs))?;
        }
        // Attendu de contrôle (ADR 0001 §4.5.7) : un écart annule tout.
        for (t, filtre) in TABLES {
            let n: i64 = tx.query_row(&format!("SELECT count(*) FROM {t} {filtre}"), [], |r| {
                r.get(0)
            })?;
            let n = if t == "frequence_personnalisee" {
                n - ajoutees
            } else {
                n
            };
            if p.en_tete.counts.get(t).copied() != Some(n as u64) {
                return Err(Echec::msg(
                    "Écart de compteurs après import : restauration annulée.",
                ));
            }
        }
        tx.commit()?;
        Ok(())
    })();
    if let Err(e) = r {
        nettoyer(&copies);
        return Err(e);
    }
    for (_, cible) in &copies {
        std::fs::rename(cible, cible.with_extension("")).map_err(|_| {
            Echec::msg("Restauration incomplète (photos) : utilisez l'export de sécurité.")
        })?;
    }
    for ancien in anciens
        .iter()
        .filter(|a| !nouveaux.contains(*a) && chemin_sur(a))
    {
        // La corbeille, hors archive, reste locale : ses fichiers aussi (dans le doute, on garde).
        let a_la_corbeille = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM corbeille WHERE instr(contenu, ?1))",
                [ancien],
                |r| r.get(0),
            )
            .unwrap_or(true);
        if a_la_corbeille {
            continue;
        }
        let _ = std::fs::remove_file(dossier.join(ancien));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const CLE_A: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    const CLE_B: &str = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";
    const CATALOGUE: &str = "INSERT INTO type_composant VALUES ('tc','t_essai','Toit','Roof',0);
        INSERT INTO categorie VALUES ('c','ext',1,'Ext','Ext');
        INSERT INTO tache (id,code,categorie_id,article_id,frequence_valeur,frequence_unite,saison,niveau,competence,recours_pro,retiree)
          VALUES ('t','x','c',NULL,1,'annee',NULL,'obligatoire','debutant',0,0);";
    const CTX: Contexte = Contexte {
        app_version: "0.1.0",
        schema_version: 1,
        catalogue_version: "0",
        device_id: "dev-source",
        created_at: "2026-12-11T20:00:00Z",
    };

    struct Poste {
        dossier: tempfile::TempDir,
        conn: Mutex<Connection>,
    }

    fn poste(cle: &str) -> Poste {
        let dossier = tempfile::tempdir().unwrap();
        let conn = db::ouvrir(&dossier.path().join("domio.db"), cle).unwrap();
        Poste {
            dossier,
            conn: Mutex::new(conn),
        }
    }

    /// Une propriété avec une réalisation et une photo (fichier réel), plus des préférences.
    fn remplir(p: &Poste, nom: &str, photo: &[u8]) {
        let c = p.conn.lock().unwrap();
        let doc = b"doc-1";
        let d = sha256_hex(doc);
        std::fs::create_dir_all(p.dossier.path().join("documents")).unwrap();
        std::fs::write(p.dossier.path().join(format!("documents/{d}.pdf")), doc).unwrap();
        let s = sha256_hex(photo);
        std::fs::create_dir_all(p.dossier.path().join("photos")).unwrap();
        std::fs::write(p.dossier.path().join(format!("photos/{s}.jpg")), photo).unwrap();
        let i = sha256_hex(b"photo-intervention");
        std::fs::write(
            p.dossier.path().join(format!("photos/{i}.jpg")),
            b"photo-intervention",
        )
        .unwrap();
        c.execute_batch(CATALOGUE).unwrap();
        c.execute_batch(&format!(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','{nom}','maison','t','t');
             INSERT INTO composant (id,propriete_id,type_id,responsabilite,created_at,updated_at) VALUES ('co','p','tc','a_verifier','t','t');
             INSERT INTO propriete_info VALUES ('p','toiture','Bardeaux',2015,NULL,'t','t');
             INSERT INTO composant_garantie (composant_id, fin, updated_at) VALUES ('co','2030-05-01','t');
             INSERT INTO composant_document (id, composant_id, nom, chemin, sha256, taille, created_at) VALUES ('d','co','facture.pdf','documents/{d}.pdf','{d}',{},'t');
             INSERT INTO occurrence VALUES ('o','p','co','t','2027-01-01',NULL,'a_faire','t','t');
             INSERT INTO realisation VALUES ('r','p','o','t',NULL,'2026-12-01',30,1250,'note','t','t');
             INSERT INTO photo VALUES ('ph','r','photos/{s}.jpg','{s}',{},'t');
             INSERT INTO tache (id,code,categorie_id,frequence_valeur,frequence_unite,niveau,competence,propriete_id) VALUES ('perso-1','perso-1','c',1,'mois','recommandee','debutant','p');
             INSERT INTO tache_traduction (tache_id,langue,titre,instructions) VALUES ('perso-1','fr','Spa',''), ('perso-1','en','Spa','');
             INSERT INTO occurrence VALUES ('o-perso','p',NULL,'perso-1','2027-02-01',NULL,'a_faire','t','t');
             INSERT INTO preference VALUES ('langue','fr'),('telegram_chat_id','42'),('device_id','local');
             INSERT INTO frequence_personnalisee VALUES ('p','t',3,'mois','t');
             INSERT INTO tache_masquee VALUES ('p','t','t'), ('p','perso-1','t');
             INSERT INTO intervention VALUES ('i','o-perso','interrompue','t','t');
             INSERT INTO intervention_commentaire VALUES ('k','o-perso','Fuite','t'), ('k2','o','Fait','t');
             INSERT INTO intervention_photo VALUES ('ip1','o-perso','a.jpg','photos/{i}.jpg','{i}',18,'t'),
               ('ip2','o','meme.jpg','photos/{s}.jpg','{s}',{},'t');",
            doc.len(),
            photo.len(),
            photo.len()
        ))
        .unwrap();
    }

    fn nombre(p: &Poste, sql: &str) -> i64 {
        p.conn
            .lock()
            .unwrap()
            .query_row(sql, [], |r| r.get(0))
            .unwrap()
    }

    fn exporter_vers(p: &Poste, dest: &Path) -> Result<(), Echec> {
        exporter(&p.conn, p.dossier.path(), &CTX, dest, &Suivi::default())
    }

    fn exporte() -> (Poste, tempfile::TempDir, PathBuf) {
        let a = poste(CLE_A);
        remplir(&a, "Maison", b"photo-1");
        let sortie = tempfile::tempdir().unwrap();
        let dest = sortie.path().join("a.domio");
        exporter_vers(&a, &dest).unwrap();
        (a, sortie, dest)
    }

    fn restaurer(b: &Poste, archive: &Path, schema: i64) -> Result<(), Echec> {
        let p = valider(archive, b.dossier.path(), schema, &Suivi::default())?;
        let r = appliquer(&mut b.conn.lock().unwrap(), b.dossier.path(), &p);
        p.nettoyer();
        r
    }

    #[test]
    fn aller_retour_sur_un_autre_poste() {
        let (a, _s, dest) = exporte();
        // Le fichier n'expose ni nom ni contenu en clair, mais son en-tête est lisible.
        let brut = std::fs::read(&dest).unwrap();
        assert!(brut.starts_with(b"DMOB\x01"));
        assert!(!brut.windows(6).any(|w| w == b"Maison"));
        assert!(!brut.windows(7).any(|w| w == b"photo-1"));
        assert!(brut.windows(12).any(|w| w == b"domio-backup"));
        assert_eq!(
            std::fs::read_dir(a.dossier.path().join(DOSSIER_EXPORT))
                .unwrap()
                .count(),
            0
        );

        let b = poste(CLE_B);
        // Le catalogue est exclu de l'archive : le poste de destination l'a déjà (même application).
        b.conn.lock().unwrap().execute_batch(CATALOGUE).unwrap();
        b.conn.lock().unwrap().execute_batch(
            "INSERT INTO preference VALUES ('telegram_chat_id','99'),('device_id','local-b'),('langue','en');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('ancien','Ancien','maison','t','t');",
        ).unwrap();
        restaurer(&b, &dest, 1).unwrap();
        // Remplacement, pas de fusion.
        assert_eq!(
            nombre(&b, "SELECT count(*) FROM propriete WHERE id='ancien'"),
            0
        );
        assert_eq!(
            nombre(&b, "SELECT count(*) FROM propriete WHERE nom='Maison'"),
            1
        );
        assert_eq!(
            nombre(
                &b,
                "SELECT annee FROM propriete_info WHERE rubrique='toiture'"
            ),
            2015
        );
        assert_eq!(nombre(&b, "SELECT cout_cents FROM realisation"), 1250);
        // Tâche personnelle (DOM-115) restaurée avec ses textes et son occurrence ; le catalogue reste intact.
        assert_eq!(
            nombre(
                &b,
                "SELECT count(*) FROM tache_traduction JOIN occurrence USING (tache_id) WHERE tache_id='perso-1'"
            ),
            2
        );
        assert_eq!(
            nombre(&b, "SELECT frequence_valeur FROM frequence_personnalisee"),
            3
        );
        assert_eq!(nombre(&b, "SELECT count(*) FROM tache_masquee"), 2);
        assert_eq!(nombre(&b, "SELECT count(*) FROM composant_garantie"), 1);
        let d = sha256_hex(b"doc-1");
        assert_eq!(
            std::fs::read(b.dossier.path().join(format!("documents/{d}.pdf"))).unwrap(),
            b"doc-1"
        );
        assert_eq!(
            nombre(
                &b,
                "SELECT count(*) FROM preference WHERE cle='langue' AND valeur='fr'"
            ),
            1
        );
        // Réglages locaux conservés : jamais exportés ni écrasés.
        assert_eq!(
            nombre(
                &b,
                "SELECT count(*) FROM preference WHERE cle='telegram_chat_id' AND valeur='99'"
            ),
            1
        );
        assert_eq!(
            nombre(
                &b,
                "SELECT count(*) FROM preference WHERE cle='device_id' AND valeur='local-b'"
            ),
            1
        );
        for contenu in [&b"photo-1"[..], b"photo-intervention"] {
            let s = sha256_hex(contenu);
            assert_eq!(
                std::fs::read(b.dossier.path().join(format!("photos/{s}.jpg"))).unwrap(),
                contenu
            );
        }
        // Chaque table exportée revient à l'identique, interventions comprises (DOM-121).
        let lignes = |p: &Poste| construire_index(&p.conn.lock().unwrap()).unwrap().octets;
        assert_eq!(lignes(&b), lignes(&a));
    }

    #[test]
    fn chaque_table_est_exportee_ou_exclue_explicitement() {
        // Catalogue (reconstruit par l'application) et corbeille (locale).
        const EXCLUES: [&str; 9] = [
            "meta",
            "type_composant",
            "categorie",
            "source",
            "article",
            "article_traduction",
            "tache_source",
            "regle",
            "corbeille",
        ];
        let p = poste(CLE_A);
        let c = p.conn.lock().unwrap();
        let mut st = c
            .prepare(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap();
        for t in st.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            let t = t.unwrap();
            assert!(
                TABLES.iter().any(|x| x.0 == t) != EXCLUES.contains(&t.as_str()),
                "table {t} : l'ajouter à TABLES (archive.rs) ou aux exclusions"
            );
        }
    }

    #[test]
    fn la_restauration_efface_les_anciennes_photos_mais_pas_celles_de_la_corbeille() {
        let (_a, _s, dest) = exporte();
        let b = poste(CLE_B);
        remplir(&b, "Ancienne", b"autre-photo");
        let chemin = |n: &str| b.dossier.path().join(format!("photos/{n}.jpg"));
        let (seule, jetee) = (sha256_hex(b"seule"), sha256_hex(b"jetee"));
        std::fs::write(chemin(&seule), b"seule").unwrap();
        std::fs::write(chemin(&jetee), b"jetee").unwrap();
        b.conn
            .lock()
            .unwrap()
            .execute_batch(&format!(
                "INSERT INTO intervention_photo VALUES ('x','o','x','photos/{seule}.jpg','{seule}',5,'t'),
                   ('y','o','y','photos/{jetee}.jpg','{jetee}',5,'t');
                 INSERT INTO corbeille (id, genre, supprime_le, contenu)
                   VALUES ('z','photo','t','photos/{jetee}.jpg');"
            ))
            .unwrap();
        restaurer(&b, &dest, 1).unwrap();
        assert!(!chemin(&seule).exists());
        assert!(chemin(&jetee).exists());
    }

    #[test]
    fn une_archive_sans_frequence_personnalisee_reste_restaurable() {
        let a = poste(CLE_A);
        remplir(&a, "Maison", b"photo-1");
        let mut index = {
            let c = a.conn.lock().unwrap();
            c.execute_batch(
                "DELETE FROM frequence_personnalisee; DELETE FROM tache_masquee;
                 DELETE FROM intervention; DELETE FROM intervention_commentaire; DELETE FROM intervention_photo;",
            )
            .unwrap();
            construire_index(&c).unwrap()
        };
        // En-tête tel qu'écrit par une version qui ignorait la table.
        index.comptes.remove("frequence_personnalisee");
        index.comptes.remove("tache_masquee");
        for t in [
            "intervention",
            "intervention_commentaire",
            "intervention_photo",
        ] {
            index.comptes.remove(t);
        }
        let total = 4 + index.octets.len() as u64 + index.blobs.iter().map(|b| b.1).sum::<u64>();
        let s = tempfile::tempdir().unwrap();
        let dest = s.path().join("ancienne.domio");
        ecrire_archive(
            &dest,
            a.dossier.path(),
            &CTX,
            &index,
            total,
            &Suivi::default(),
        )
        .unwrap();
        let b = poste(CLE_B);
        b.conn
            .lock()
            .unwrap()
            .execute_batch(&format!(
                "{CATALOGUE} INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('z','Z','maison','t','t');
                 INSERT INTO frequence_personnalisee VALUES ('z','t',5,'jour','t');"
            ))
            .unwrap();
        restaurer(&b, &dest, 1).unwrap();
        // Remplacement : le choix local absent de l'archive disparaît.
        assert_eq!(
            nombre(&b, "SELECT count(*) FROM frequence_personnalisee"),
            0
        );
        assert_eq!(nombre(&b, "SELECT count(*) FROM realisation"), 1);
    }

    #[test]
    fn une_archive_a_frequence_globale_est_reprise_sur_chaque_propriete() {
        let a = poste(CLE_A);
        remplir(&a, "Maison", b"photo-1");
        let index = {
            let c = a.conn.lock().unwrap();
            // Forme de la table avant DOM-123 : sans propriété.
            c.execute_batch(
                "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('q','C','maison','t','t');
                 DROP VIEW tache_frequence_effective; DROP TABLE frequence_personnalisee;
                 CREATE TABLE frequence_personnalisee (tache_id TEXT PRIMARY KEY, frequence_valeur INTEGER,
                   frequence_unite TEXT, updated_at TEXT);
                 INSERT INTO frequence_personnalisee VALUES ('t',3,'mois','t'), ('perso-1',2,'mois','t');",
            )
            .unwrap();
            construire_index(&c).unwrap()
        };
        let total = 4 + index.octets.len() as u64 + index.blobs.iter().map(|b| b.1).sum::<u64>();
        let s = tempfile::tempdir().unwrap();
        let dest = s.path().join("globale.domio");
        ecrire_archive(
            &dest,
            a.dossier.path(),
            &CTX,
            &index,
            total,
            &Suivi::default(),
        )
        .unwrap();
        let b = poste(CLE_B);
        b.conn.lock().unwrap().execute_batch(CATALOGUE).unwrap();
        restaurer(&b, &dest, 1).unwrap();
        assert_eq!(
            nombre(
                &b,
                "SELECT count(*) FROM frequence_personnalisee WHERE tache_id='t' AND frequence_valeur=3"
            ),
            2
        );
        assert_eq!(
            nombre(
                &b,
                "SELECT count(*) FROM frequence_personnalisee WHERE tache_id='perso-1' AND propriete_id='p'"
            ),
            1
        );
        assert_eq!(
            nombre(&b, "SELECT count(*) FROM frequence_personnalisee"),
            3
        );
    }

    #[test]
    fn grosse_charge_sur_plusieurs_blocs() {
        let a = poste(CLE_A);
        let gros: Vec<u8> = (0..(2 * TAILLE_BLOC + 123))
            .map(|i| (i % 251) as u8)
            .collect();
        remplir(&a, "Gros", &gros);
        let s = tempfile::tempdir().unwrap();
        let dest = s.path().join("g.domio");
        let suivi = Suivi::default();
        exporter(&a.conn, a.dossier.path(), &CTX, &dest, &suivi).unwrap();
        // La progression reflète les octets de charge utile réellement écrits.
        assert_eq!(suivi.fait.load(Relaxed), suivi.total.load(Relaxed));
        assert!(suivi.total.load(Relaxed) > gros.len() as u64);
        let b = poste(CLE_B);
        b.conn.lock().unwrap().execute_batch(CATALOGUE).unwrap();
        restaurer(&b, &dest, 1).unwrap();
        let sh = sha256_hex(&gros);
        assert_eq!(
            std::fs::read(b.dossier.path().join(format!("photos/{sh}.jpg"))).unwrap(),
            gros
        );
    }

    fn refusee(modifier: impl FnOnce(&mut Vec<u8>), schema: i64) -> String {
        let (_a, _s, dest) = exporte();
        let mut brut = std::fs::read(&dest).unwrap();
        modifier(&mut brut);
        std::fs::write(&dest, brut).unwrap();
        let b = poste(CLE_B);
        b.conn.lock().unwrap().execute_batch(CATALOGUE).unwrap();
        let e = restaurer(&b, &dest, schema).unwrap_err().texte();
        // Rien n'a été écrit : ni données, ni dossier de travail.
        assert_eq!(nombre(&b, "SELECT count(*) FROM propriete"), 0);
        let travail = b.dossier.path().join(DOSSIER_RESTAURATION);
        assert!(std::fs::read_dir(travail).map_or(true, |mut d| d.next().is_none()));
        e
    }

    #[test]
    fn une_archive_sans_taches_personnelles_dans_ses_compteurs_se_restaure() {
        let a = poste(CLE_A);
        remplir(&a, "Maison", b"photo-1");
        a.conn
            .lock()
            .unwrap()
            .execute_batch(
                "DELETE FROM occurrence WHERE id='o-perso'; DELETE FROM tache WHERE id='perso-1';
                 DELETE FROM tache_masquee;",
            )
            .unwrap();
        // En-tête tel qu'écrit avant la migration 0014 : ni `tache` ni `tache_traduction`.
        let mut index = construire_index(&a.conn.lock().unwrap()).unwrap();
        index.comptes.retain(|t, _| !t.starts_with("tache"));
        let total = 4 + index.octets.len() as u64 + index.blobs.iter().map(|b| b.1).sum::<u64>();
        let sortie = tempfile::tempdir().unwrap();
        let dest = sortie.path().join("ancienne.domio");
        ecrire_archive(
            &dest,
            a.dossier.path(),
            &CTX,
            &index,
            total,
            &Suivi::default(),
        )
        .unwrap();
        let b = poste(CLE_B);
        b.conn.lock().unwrap().execute_batch(CATALOGUE).unwrap();
        restaurer(&b, &dest, 1).unwrap();
        assert_eq!(nombre(&b, "SELECT count(*) FROM propriete"), 1);
    }

    #[test]
    fn les_archives_invalides_sont_refusees() {
        assert!(refusee(|b| b[0] = b'X', 1).contains("pas une archive"));
        assert!(refusee(|b| b[4] = 9, 1).contains("Version de format"));
        // En-tête tronqué ou longueur incohérente.
        assert!(refusee(|b| b.truncate(30), 1).contains("corrompue"));
        assert!(
            refusee(|b| b[5..9].copy_from_slice(&u32::MAX.to_le_bytes()), 1).contains("corrompue")
        );
        // Charge utile tronquée au milieu d'un bloc, ou octet altéré.
        assert!(
            refusee(
                |b| {
                    let n = b.len();
                    b.truncate(n - 20)
                },
                1
            )
            .contains("corrompue")
        );
        assert!(
            refusee(
                |b| {
                    let n = b.len();
                    b[n - 30] ^= 1
                },
                1
            )
            .contains("corrompue")
        );
        // Octets en trop après la charge utile.
        assert!(refusee(|b| b.push(0), 1).contains("corrompue"));
        // En-tête modifié après coup (données associées) : valeur de même longueur.
        assert!(
            refusee(
                |b| {
                    let i = b.windows(5).position(|w| w == b"0.1.0").unwrap();
                    b[i + 4] = b'1';
                },
                1
            )
            .contains("corrompue")
        );
        // Schéma plus récent que celui de l'application.
        assert!(refusee(|_| {}, 0).contains("plus récente"));
    }

    #[test]
    fn une_photo_modifiee_ou_absente_interrompt_l_export_sans_rien_laisser() {
        for supprimer in [false, true] {
            let a = poste(CLE_A);
            remplir(&a, "Maison", b"photo-1");
            let chemin = a
                .dossier
                .path()
                .join(format!("photos/{}.jpg", sha256_hex(b"photo-1")));
            if supprimer {
                std::fs::remove_file(&chemin).unwrap();
            } else {
                std::fs::write(&chemin, b"photo-2").unwrap();
            }
            let s = tempfile::tempdir().unwrap();
            assert!(exporter_vers(&a, &s.path().join("a.domio")).is_err());
            assert_eq!(std::fs::read_dir(s.path()).unwrap().count(), 0);
            assert_eq!(
                std::fs::read_dir(a.dossier.path().join(DOSSIER_EXPORT))
                    .unwrap()
                    .count(),
                0
            );
        }
    }

    #[test]
    fn l_annulation_interrompt_l_ecriture() {
        let a = poste(CLE_A);
        remplir(&a, "Maison", b"photo-1");
        let index = construire_index(&a.conn.lock().unwrap()).unwrap();
        let suivi = Suivi::default();
        suivi.annule.store(true, Relaxed);
        let r = ecrire_archive(
            &a.dossier.path().join("t.tmp"),
            a.dossier.path(),
            &CTX,
            &index,
            10,
            &suivi,
        );
        assert!(matches!(r, Err(Echec::Annule)));
    }

    #[test]
    fn un_import_refuse_laisse_les_donnees_intactes() {
        let (_a, _s, dest) = exporte();
        // Poste sans catalogue : l'échéance de l'archive viole une clé étrangère.
        let b = poste(CLE_B);
        b.conn.lock().unwrap().execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('garde','Garde','maison','t','t');",
        ).unwrap();
        assert!(restaurer(&b, &dest, 1).is_err());
        assert_eq!(
            nombre(&b, "SELECT count(*) FROM propriete WHERE id='garde'"),
            1
        );
        assert_eq!(nombre(&b, "SELECT count(*) FROM propriete"), 1);
        let s = sha256_hex(b"photo-1");
        assert!(!b.dossier.path().join(format!("photos/{s}.jpg")).exists());
        assert!(
            !b.dossier
                .path()
                .join(format!("photos/{s}.jpg.restaure"))
                .exists()
        );
    }

    #[test]
    fn les_chemins_dangereux_sont_refuses() {
        assert!(chemin_sur("photos/a.jpg"));
        for c in [
            "",
            "../a",
            "a/../../b",
            "/etc/passwd",
            "C:\\a",
            "C:a",
            "\\\\h\\p\\a",
        ] {
            assert!(!chemin_sur(c), "{c}");
        }
    }

    #[test]
    fn purge_les_temporaires_orphelins() {
        let d = tempfile::tempdir().unwrap();
        for n in [DOSSIER_EXPORT, DOSSIER_RESTAURATION] {
            std::fs::create_dir_all(d.path().join(n)).unwrap();
            std::fs::write(d.path().join(n).join("x"), b"x").unwrap();
        }
        purger_temporaires(d.path());
        assert!(
            !d.path().join(DOSSIER_EXPORT).exists()
                && !d.path().join(DOSSIER_RESTAURATION).exists()
        );
    }
}
