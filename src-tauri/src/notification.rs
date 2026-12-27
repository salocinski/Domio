//! Récapitulatif Telegram (mode sans fenêtre `--notify`) et tâche planifiée Windows (DOM-83, ADR 0004).
//!
//! Codes de sortie de `--notify` : 0 = envoyé ou rien à envoyer, 1 = échec (consigné au journal),
//! 2 = argument invalide. Aucun message d'erreur réseau ni jeton n'est écrit : codes fixes seulement.

use crate::{db, journal, reponses, secrets};
use rusqlite::Connection;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

// Doit rester égal à `identifier` de tauri.conf.json (vérifié par un test).
const IDENTIFIANT: &str = "ca.domio.app";
const TACHE: &str = "Domio - Notifications";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Lignes max. du message : Telegram refuse au-delà de 4096 caractères.
const MAX_LIGNES: usize = 30;
/// Longueur au-delà de laquelle on n'ajoute plus de tâche : garde la place des garanties et du mode d'emploi.
const MAX_CARACTERES: usize = 2500;
const AIDE_REPONSE: &str = "\n\nPour répondre, touchez /fait_… (terminée) ou /reporter_… (+7 jours). Durée et coût facultatifs : envoyez /fait_… 45min 12,50€ (l'un, l'autre ou les deux ; 1h30 accepté), même après avoir touché la commande. / Optional duration and cost: send /fait_… 45min 12.50€, even after tapping the command. Domio lit les réponses à son prochain lancement ou envoi ; Telegram ne les garde que 24 h.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cadence {
    Quotidienne,
    Hebdomadaire,
    Bihebdomadaire,
    Mensuelle,
}

impl Cadence {
    pub fn depuis(s: &str) -> Option<Self> {
        match s {
            "quotidienne" => Some(Self::Quotidienne),
            "hebdomadaire" => Some(Self::Hebdomadaire),
            "bihebdomadaire" => Some(Self::Bihebdomadaire),
            "mensuelle" => Some(Self::Mensuelle),
            _ => None,
        }
    }

    fn nom(self) -> &'static str {
        match self {
            Self::Quotidienne => "quotidienne",
            Self::Hebdomadaire => "hebdomadaire",
            Self::Bihebdomadaire => "bihebdomadaire",
            Self::Mensuelle => "mensuelle",
        }
    }

    /// Jours couverts après aujourd'hui : la semaine s'arrête la veille du prochain envoi.
    fn horizon(self) -> &'static str {
        match self {
            Self::Quotidienne => "+0 days",
            Self::Hebdomadaire => "+6 days",
            Self::Bihebdomadaire => "+13 days",
            // shortcut: 30 jours ; le « 1er jour choisi du mois » espace les envois de 28 à 35 jours, le reste ressort en retard à l'envoi suivant.
            Self::Mensuelle => "+30 days",
        }
    }
}

/// Types de notification actifs dans le récapitulatif (préférences individuelles, DOM-044).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Types {
    retards: bool,
    a_venir: bool,
}

impl Types {
    const TOUS: Types = Types {
        retards: true,
        a_venir: true,
    };

    /// Liste « retards,avenir » ; absente = tous (anciennes tâches planifiées) ; jeton inconnu ou liste vide = refus.
    pub fn depuis(s: Option<&str>) -> Option<Self> {
        let Some(s) = s else { return Some(Self::TOUS) };
        let mut t = Types {
            retards: false,
            a_venir: false,
        };
        for j in s.split(',') {
            match j {
                "retards" => t.retards = true,
                "avenir" => t.a_venir = true,
                _ => return None,
            }
        }
        (t.retards || t.a_venir).then_some(t)
    }

    fn arg(self) -> &'static str {
        match (self.retards, self.a_venir) {
            (true, true) => "retards,avenir",
            (true, false) => "retards",
            _ => "avenir",
        }
    }
}

struct Ligne {
    /// Début de l'identifiant d'occurrence, repris dans les commandes de réponse.
    code: String,
    titre: String,
    echeance: String,
    obligatoire: bool,
}

/// Occurrences ouvertes échues d'ici la fin de la période (en retard comprises), les plus anciennes d'abord.
// shortcut: titres en français et sans nom de propriété (la langue est en localStorage, hors de portée d'`--notify`) ; à revoir avec la table preference.
fn lignes(conn: &Connection, c: Cadence) -> Result<(String, Vec<Ligne>), rusqlite::Error> {
    let aujourdhui: String = conn.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
    let mut st = conn.prepare(
        "SELECT tt.titre, o.echeance, ta.niveau = 'obligatoire', substr(o.id, 1, ?2)
         FROM occurrence o
         JOIN tache ta ON ta.id = o.tache_id
         JOIN tache_traduction tt ON tt.tache_id = ta.id AND tt.langue = 'fr'
         WHERE o.statut IN ('a_faire','planifiee','reportee')
           AND o.echeance <= date('now','localtime', ?1)
           AND NOT EXISTS(SELECT 1 FROM tache_masquee_effective m
                          WHERE m.propriete_id = o.propriete_id AND m.tache_id = o.tache_id)
         ORDER BY o.echeance, tt.titre",
    )?;
    let v = st
        .query_map(
            rusqlite::params![c.horizon(), reponses::LONGUEUR_CODE as i64],
            |r| {
                Ok(Ligne {
                    code: r.get(3)?,
                    titre: r.get(0)?,
                    echeance: r.get(1)?,
                    obligatoire: r.get(2)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok((aujourdhui, v))
}

/// None quand il n'y a rien à signaler : aucun message vide n'est envoyé.
fn composer(c: Cadence, aujourdhui: &str, lignes: &[Ligne], types: Types) -> Option<String> {
    // Un type désactivé n'apparaît pas : en retard = échéance passée, à venir = aujourd'hui et après.
    let lignes: Vec<&Ligne> = lignes
        .iter()
        .filter(|l| {
            if l.echeance.as_str() < aujourdhui {
                types.retards
            } else {
                types.a_venir
            }
        })
        .collect();
    if lignes.is_empty() {
        return None;
    }
    let mut m = format!(
        "Domio : récapitulatif {}\n",
        match c {
            Cadence::Quotidienne => "du jour",
            Cadence::Hebdomadaire => "de la semaine",
            Cadence::Bihebdomadaire => "des deux semaines",
            Cadence::Mensuelle => "du mois",
        }
    );
    // Rappels critiques (retard ou priorité élevée) en tête, puis à échéance (aujourd'hui), puis avant échéance.
    let section = |l: &Ligne| {
        if l.echeance.as_str() < aujourdhui || l.obligatoire {
            0
        } else if l.echeance.as_str() == aujourdhui {
            1
        } else {
            2
        }
    };
    let mut triees = lignes.clone();
    triees.sort_by_key(|l| section(l)); // tri stable : l'ordre par échéance est conservé
    let mut courante = None;
    let mut affichees = 0;
    for l in triees.iter().take(MAX_LIGNES) {
        if m.chars().count() > MAX_CARACTERES {
            break;
        }
        affichees += 1;
        let s = section(l);
        if courante != Some(s) {
            courante = Some(s);
            m += match s {
                0 => "\n\nÀ traiter en priorité :",
                1 => "\n\nÀ échéance aujourd'hui :",
                _ => "\n\nAvant échéance :",
            };
        }
        let retard = if l.echeance.as_str() < aujourdhui {
            " (en retard)"
        } else {
            ""
        };
        let prio = if l.obligatoire {
            " [priorité élevée]"
        } else {
            ""
        };
        m += &format!("\n- {} : {}{retard}{prio}", l.echeance, l.titre);
        m += &format!("\n  /fait_{0}  /reporter_{0}", l.code);
    }
    if lignes.len() > affichees {
        m += &format!("\n… et {} autres.", lignes.len() - affichees);
    }
    m += AIDE_REPONSE;
    Some(m)
}

/// Préavis de fin de garantie (DOM-107) : plus long que le plus grand écart entre deux envois (35 jours).
const PREAVIS_GARANTIE: &str = "+45 days";
const MAX_GARANTIES: usize = 10;

/// Ni libellé, fournisseur ni notes (texte libre, amendement v0.3 §4) : type du composant et nom de propriété.
struct Garantie {
    composant_id: String,
    fin: String,
    type_composant: String,
    propriete: String,
}

/// Garanties qui finissent bientôt et pas encore signalées pour cette date de fin (une fin modifiée re-signale).
fn garanties(conn: &Connection) -> Result<Vec<Garantie>, rusqlite::Error> {
    let mut st = conn.prepare(
        "SELECT g.composant_id, g.fin, tc.libelle_fr, substr(p.nom, 1, 40)
         FROM composant_garantie g
         JOIN composant c ON c.id = g.composant_id
         JOIN type_composant tc ON tc.id = c.type_id
         JOIN propriete p ON p.id = c.propriete_id
         WHERE g.fin BETWEEN date('now','localtime') AND date('now','localtime', ?1)
           AND NOT EXISTS (SELECT 1 FROM preference
                           WHERE cle = 'garantie_alertee:' || g.composant_id AND valeur = g.fin)
         ORDER BY g.fin, g.composant_id
         LIMIT ?2",
    )?;
    st.query_map(
        rusqlite::params![PREAVIS_GARANTIE, MAX_GARANTIES as i64],
        |r| {
            Ok(Garantie {
                composant_id: r.get(0)?,
                fin: r.get(1)?,
                type_composant: r.get(2)?,
                propriete: r.get(3)?,
            })
        },
    )?
    .collect()
}

/// À appeler après un envoi réussi seulement : un échec laisse l'alerte pour le prochain passage.
fn marquer_alertees(conn: &Connection, g: &[Garantie]) -> Result<(), rusqlite::Error> {
    for g in g {
        conn.execute(
            "INSERT OR REPLACE INTO preference (cle, valeur) VALUES ('garantie_alertee:' || ?1, ?2)",
            [&g.composant_id, &g.fin],
        )?;
    }
    Ok(())
}

/// Ajoute la section des garanties au récapitulatif, ou en crée un s'il n'y a qu'elles à signaler.
fn avec_garanties(message: Option<String>, garanties: &[Garantie]) -> Option<String> {
    if garanties.is_empty() {
        return message;
    }
    let mut m = message.unwrap_or_else(|| "Domio : rappel\n".into());
    m += "\n\nGaranties bientôt terminées :";
    for g in garanties {
        m += &format!("\n- {} : {} ({})", g.fin, g.type_composant, g.propriete);
    }
    Some(m)
}

fn dossier_donnees() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(IDENTIFIANT))
}

/// Ok(code de journal) ou Err(code de journal).
fn recapitulatif(c: Cadence, types: Types) -> Result<&'static str, &'static str> {
    let dossier = dossier_donnees().ok_or("notify_dossier")?;
    journal::init(&dossier);
    let chemin = dossier.join("domio.db");
    if !chemin.exists() {
        return Err("notify_base_absente");
    }
    let cle = secrets::cle_base(true).map_err(|_| "notify_cle")?;
    let conn = db::ouvrir(&chemin, &cle).map_err(|_| "notify_base")?;
    // Les réponses d'abord, pour que le récapitulatif en tienne compte ; un échec n'empêche pas l'envoi.
    let liaison = reponses::liaison();
    if let Some((client, conversation)) = &liaison
        && let Err(code) = reponses::lire(&conn, client, *conversation)
    {
        journal::consigner(code);
    }
    let (aujourdhui, l) = lignes(&conn, c).map_err(|_| "notify_lecture")?;
    // Les garanties suivent le type « à venir » des préférences.
    let g = if types.a_venir {
        garanties(&conn).map_err(|_| "notify_lecture")?
    } else {
        Vec::new()
    };
    let Some(texte) = avec_garanties(composer(c, &aujourdhui, &l, types), &g) else {
        return Ok("notify_rien");
    };
    let (client, conversation) = liaison.ok_or("notify_non_configure")?;
    client
        .envoyer(conversation, &texte)
        .map_err(|_| "notify_echec")?;
    marquer_alertees(&conn, &g).map_err(|_| "notify_marquage")?;
    Ok("notify_envoye")
}

/// Point d'entrée de `--notify <cadence>` : renvoie le code de sortie du processus.
pub fn executer(cadence: Option<&str>, types: Option<&str>) -> i32 {
    let (Some(c), Some(types)) = (cadence.and_then(Cadence::depuis), Types::depuis(types)) else {
        return 2;
    };
    match recapitulatif(c, types) {
        Ok(code) => {
            journal::consigner(code);
            0
        }
        Err(code) => {
            journal::consigner(code);
            1
        }
    }
}

fn heure_valide(h: &str) -> bool {
    let b = h.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit())
        && h[..2].parse::<u8>().is_ok_and(|v| v < 24)
        && h[3..].parse::<u8>().is_ok_and(|v| v < 60)
}

/// Jour de la semaine, 1 = lundi … 7 = dimanche (noms XML du Planificateur de tâches).
const JOURS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MOIS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn echapper(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Définition XML de la tâche : seule voie de `schtasks` pour « exécuter dès que possible après un
/// démarrage manqué » (`StartWhenAvailable`), exigé par l'ADR 0004.
fn xml_tache(exe: &str, c: Cadence, jour: u8, heure: &str, types: Types) -> String {
    let j = JOURS[usize::from(jour) - 1];
    let semaines = |n| {
        format!(
            "<ScheduleByWeek><WeeksInterval>{n}</WeeksInterval><DaysOfWeek><{j}/></DaysOfWeek></ScheduleByWeek>"
        )
    };
    let declencheur = match c {
        Cadence::Quotidienne => {
            "<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>".to_string()
        }
        Cadence::Hebdomadaire => semaines(1),
        // Phase des deux semaines ancrée sur le StartBoundary (fixe).
        Cadence::Bihebdomadaire => semaines(2),
        // Premier <jour> de chaque mois.
        Cadence::Mensuelle => format!(
            "<ScheduleByMonthDayOfWeek><Weeks><Week>1</Week></Weeks><DaysOfWeek><{j}/></DaysOfWeek><Months>{}</Months></ScheduleByMonthDayOfWeek>",
            MOIS.iter().map(|m| format!("<{m}/>")).collect::<String>()
        ),
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><CalendarTrigger><StartBoundary>2026-01-01T{heure}:00</StartBoundary><Enabled>true</Enabled>{declencheur}</CalendarTrigger></Triggers>
  <Principals><Principal id="Auteur"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <StartWhenAvailable>true</StartWhenAvailable>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT2M</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Auteur"><Exec><Command>{}</Command><Arguments>--notify {} {}</Arguments></Exec></Actions>
</Task>"#,
        echapper(exe),
        c.nom(),
        types.arg()
    )
}

fn schtasks(args: &[&str]) -> bool {
    Command::new("schtasks")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// (Re)crée la tâche planifiée Windows de l'utilisateur courant.
#[tauri::command]
pub fn notification_planifier(
    cadence: String,
    heure: String,
    types: Option<String>,
    jour: Option<u8>,
) -> Result<(), String> {
    let c = Cadence::depuis(&cadence).ok_or("Cadence invalide.")?;
    let types = Types::depuis(types.as_deref()).ok_or("Types de notification invalides.")?;
    if !heure_valide(&heure) {
        return Err("Heure invalide.".into());
    }
    // Absent = lundi (anciennes préférences).
    let jour = jour.unwrap_or(1);
    if !(1..=7).contains(&jour) {
        return Err("Jour invalide.".into());
    }
    let exe = std::env::current_exe().map_err(|_| "Exécutable introuvable.")?;
    // schtasks n'accepte le XML qu'en UTF-16 avec marque d'ordre des octets.
    let xml = xml_tache(&exe.to_string_lossy(), c, jour, &heure, types);
    let mut octets = vec![0xFF, 0xFE];
    octets.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    let fichier = std::env::temp_dir().join(format!("domio-tache-{}.xml", std::process::id()));
    std::fs::write(&fichier, octets).map_err(|_| "Planification impossible.")?;
    let ok = schtasks(&[
        "/Create",
        "/TN",
        TACHE,
        "/XML",
        &fichier.to_string_lossy(),
        "/F",
    ]);
    let _ = std::fs::remove_file(&fichier);
    if ok {
        Ok(())
    } else {
        Err("Planification impossible.".into())
    }
}

/// Supprime la tâche ; une tâche déjà absente n'est pas une erreur.
#[tauri::command]
pub fn notification_deplanifier() -> Result<(), String> {
    if schtasks(&["/Delete", "/TN", TACHE, "/F"]) || !schtasks(&["/Query", "/TN", TACHE]) {
        Ok(())
    } else {
        Err("Suppression de la planification impossible.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ligne(titre: &str, echeance: &str, obligatoire: bool) -> Ligne {
        Ligne {
            code: "0123abcd".into(),
            titre: titre.into(),
            echeance: echeance.into(),
            obligatoire,
        }
    }

    #[test]
    fn garantie_signalee_une_fois_sans_texte_libre() {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), &"0".repeat(64)).unwrap();
        c.execute_batch(
            "INSERT INTO type_composant (id, code, libelle_fr, libelle_en) VALUES ('ty','ty','Toiture','Roof');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','Maison','maison','t','t');
             INSERT INTO composant (id, propriete_id, type_id, libelle, created_at, updated_at)
               VALUES ('proche','p','ty','secret','t','t'), ('loin','p','ty',NULL,'t','t'), ('finie','p','ty',NULL,'t','t');
             INSERT INTO composant_garantie (composant_id, fin, fournisseur, notes, updated_at) VALUES
               ('proche', date('now','localtime','+45 days'),'secret','secret','t'),
               ('loin', date('now','localtime','+46 days'),NULL,NULL,'t'),
               ('finie', date('now','localtime','-1 day'),NULL,NULL,'t');",
        )
        .unwrap();
        let g = garanties(&c).unwrap();
        assert_eq!(g.len(), 1);
        let m = avec_garanties(None, &g).unwrap();
        assert!(m.contains("Toiture (Maison)") && !m.contains("secret"));
        marquer_alertees(&c, &g).unwrap();
        assert!(garanties(&c).unwrap().is_empty());
        // Garantie prolongée ou corrigée : nouvelle alerte.
        c.execute(
            "UPDATE composant_garantie SET fin = date('now','localtime','+10 days') WHERE composant_id='proche'",
            [],
        )
        .unwrap();
        assert_eq!(garanties(&c).unwrap().len(), 1);
        assert_eq!(avec_garanties(None, &[]), None);
    }

    #[test]
    fn types_analyses_et_filtres() {
        assert_eq!(Types::depuis(None), Some(Types::TOUS));
        assert_eq!(Types::depuis(Some("avenir,retards")), Some(Types::TOUS));
        assert_eq!(Types::depuis(Some("")), None);
        assert_eq!(Types::depuis(Some("retards,x")), None);
        let l = [
            ligne("Passée", "2026-05-08", false),
            ligne("Jour", "2026-05-10", false),
        ];
        let seuls = |t| {
            composer(
                Cadence::Quotidienne,
                "2026-05-10",
                &l,
                Types::depuis(Some(t)).unwrap(),
            )
        };
        let r = seuls("retards").unwrap();
        assert!(r.contains("Passée") && !r.contains("Jour"));
        let a = seuls("avenir").unwrap();
        assert!(a.contains("Jour") && !a.contains("Passée"));
        // Rien de retenu après filtrage : aucun message.
        let rien = composer(
            Cadence::Quotidienne,
            "2026-05-10",
            &l[..1],
            Types::depuis(Some("avenir")).unwrap(),
        );
        assert_eq!(rien, None);
    }

    #[test]
    fn cadence_inconnue_refusee() {
        assert_eq!(Cadence::depuis("hebdomadaire"), Some(Cadence::Hebdomadaire));
        assert_eq!(Cadence::depuis("mensuelle"), Some(Cadence::Mensuelle));
        assert_eq!(
            Cadence::depuis("bihebdomadaire"),
            Some(Cadence::Bihebdomadaire)
        );
        assert_eq!(Cadence::depuis("annuelle"), None);
        assert_eq!(executer(Some("x"), None), 2);
        assert_eq!(executer(None, None), 2);
        assert_eq!(executer(Some("quotidienne"), Some("inconnu")), 2);
    }

    #[test]
    fn heures_valides_et_invalides() {
        for h in ["00:00", "08:05", "23:59"] {
            assert!(heure_valide(h), "{h}");
        }
        for h in [
            "24:00", "12:60", "8:00", "08-00", "ab:cd", "", "08:000", "é8:00",
        ] {
            assert!(!heure_valide(h), "{h}");
        }
    }

    #[test]
    fn message_vide_si_rien_a_signaler() {
        assert_eq!(
            composer(Cadence::Quotidienne, "2026-05-01", &[], Types::TOUS),
            None
        );
    }

    #[test]
    fn message_marque_retard_et_priorite() {
        let m = composer(
            Cadence::Hebdomadaire,
            "2026-05-10",
            &[
                ligne("Test détecteur", "2026-05-08", true),
                ligne("Gouttières", "2026-05-12", false),
            ],
            Types::TOUS,
        )
        .unwrap();
        assert!(m.contains("de la semaine"));
        assert!(m.contains("- 2026-05-08 : Test détecteur (en retard) [priorité élevée]"));
        assert!(
            m.contains("- 2026-05-12 : Gouttières\n") || m.ends_with("- 2026-05-12 : Gouttières")
        );
    }

    #[test]
    fn message_regroupe_les_critiques_en_tete_et_distingue_les_echeances() {
        let m = composer(
            Cadence::Hebdomadaire,
            "2026-05-10",
            &[
                ligne("Retard", "2026-05-08", false),
                ligne("Aujourd'hui", "2026-05-10", false),
                ligne("Futur", "2026-05-12", false),
                ligne("Prioritaire futur", "2026-05-13", true),
            ],
            Types::TOUS,
        )
        .unwrap();
        let pos = |s: &str| m.find(s).unwrap_or_else(|| panic!("absent : {s}"));
        assert!(pos("À traiter en priorité") < pos("Retard"));
        assert!(pos("Retard") < pos("Prioritaire futur"));
        assert!(pos("Prioritaire futur") < pos("À échéance aujourd'hui"));
        assert!(pos("À échéance aujourd'hui") < pos("Aujourd'hui"));
        assert!(pos("Aujourd'hui") < pos("Avant échéance"));
        assert!(pos("Avant échéance") < pos("Futur"));
    }

    #[test]
    fn preferences_retire_les_rappels_et_leurs_sections() {
        let l = [
            ligne("Retard", "2026-05-08", false),
            ligne("Futur", "2026-05-12", false),
        ];
        let m = composer(
            Cadence::Quotidienne,
            "2026-05-10",
            &l,
            Types::depuis(Some("avenir")).unwrap(),
        )
        .unwrap();
        assert!(!m.contains("Retard") && !m.contains("À traiter") && m.contains("Avant échéance"));
        let m = composer(
            Cadence::Quotidienne,
            "2026-05-10",
            &l,
            Types::depuis(Some("retards")).unwrap(),
        )
        .unwrap();
        assert!(!m.contains("Futur") && !m.contains("Avant échéance") && m.contains("À traiter"));
    }

    #[test]
    fn message_tronque_les_longues_listes() {
        let l: Vec<Ligne> = (0..MAX_LIGNES + 5)
            .map(|i| ligne(&format!("t{i}"), "2026-05-10", false))
            .collect();
        let m = composer(Cadence::Quotidienne, "2026-05-10", &l, Types::TOUS).unwrap();
        assert!(m.contains("… et 5 autres."));
        assert!(m.contains("/fait_0123abcd  /reporter_0123abcd") && m.ends_with("24 h."));
        // Titres longs : la liste s'arrête avant la limite de Telegram (4096).
        let longs: Vec<Ligne> = (0..MAX_LIGNES)
            .map(|_| ligne(&"x".repeat(200), "2026-05-10", false))
            .collect();
        let m = composer(Cadence::Quotidienne, "2026-05-10", &longs, Types::TOUS).unwrap();
        assert!(m.chars().count() < 3500 && m.contains("autres."));
        assert!(m.len() < 4096);
    }

    #[test]
    fn xml_selon_la_cadence_et_echappement() {
        let q = xml_tache(
            r"C:\A&B\domio.exe",
            Cadence::Quotidienne,
            1,
            "07:30",
            Types::TOUS,
        );
        assert!(q.contains("<DaysInterval>1</DaysInterval>"));
        assert!(q.contains("T07:30:00"));
        assert!(q.contains("<StartWhenAvailable>true</StartWhenAvailable>"));
        assert!(q.contains(r"C:\A&amp;B\domio.exe"));
        assert!(q.contains("--notify quotidienne"));
        let h = xml_tache(
            "d.exe",
            Cadence::Hebdomadaire,
            1,
            "07:30",
            Types::depuis(Some("retards")).unwrap(),
        );
        assert!(h.contains("<Monday/>") && h.contains("--notify hebdomadaire retards"));
        let x = |c, j| xml_tache("d.exe", c, j, "07:30", Types::TOUS);
        let b = x(Cadence::Bihebdomadaire, 5);
        assert!(b.contains("<WeeksInterval>2</WeeksInterval>") && b.contains("<Friday/>"));
        let m = x(Cadence::Mensuelle, 7);
        assert!(m.contains("<Week>1</Week>") && m.contains("<Sunday/>"));
        assert!(m.contains("<January/>") && m.contains("<December/>"));
        assert!(m.contains("--notify mensuelle"));
        assert!(q.contains("--notify quotidienne retards,avenir"));
    }

    #[test]
    fn identifiant_egal_a_la_configuration_tauri() {
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains(&format!("\"identifier\": \"{IDENTIFIANT}\"")));
    }

    #[test]
    fn lit_les_occurrences_ouvertes_echues_dans_la_periode() {
        let d = tempfile::tempdir().unwrap();
        let cle = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let c = crate::db::ouvrir(&d.path().join("domio.db"), cle).unwrap();
        c.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
        c.execute_batch(
            "INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence)
               VALUES ('t1','a','c',1,'mois','obligatoire','debutant'), ('t2','b','c',1,'mois','facultative','debutant');
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions)
               VALUES ('t1','fr','Alpha','x'), ('t2','fr','Beta','x');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at) VALUES
               ('o1','p','t1', date('now','localtime','-3 days'), 'a_faire', '', ''),
               ('o2','p','t2', date('now','localtime','+3 days'), 'a_faire', '', ''),
               ('o3','p','t2', date('now','localtime','+9 days'), 'a_faire', '', ''),
               ('o4','p','t2', date('now','localtime','-1 days'), 'terminee', '', '');",
        )
        .unwrap();
        let (_, jour) = lignes(&c, Cadence::Quotidienne).unwrap();
        assert_eq!(
            jour.iter().map(|l| l.titre.as_str()).collect::<Vec<_>>(),
            ["Alpha"]
        );
        assert!(jour[0].obligatoire);
        let (_, semaine) = lignes(&c, Cadence::Hebdomadaire).unwrap();
        assert_eq!(semaine.len(), 2);
        let (_, bi) = lignes(&c, Cadence::Bihebdomadaire).unwrap();
        assert_eq!(bi.len(), 3);
        let (_, mois) = lignes(&c, Cadence::Mensuelle).unwrap();
        assert_eq!(mois.len(), 3);
        // Une tâche masquée (DOM-117) n'est plus rappelée.
        c.execute("INSERT INTO tache_masquee VALUES ('p','t2','t')", [])
            .unwrap();
        let (_, apres) = lignes(&c, Cadence::Mensuelle).unwrap();
        assert_eq!(apres.len(), 1);
    }
}
