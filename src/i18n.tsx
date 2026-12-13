import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

export const LANGUES = ["fr", "en"] as const;
export type Langue = (typeof LANGUES)[number];

// Textes de l'interface uniquement. Le contenu métier (catalogue) vit en base dans les tables
// *_traduction ; les notes et documents de l'utilisateur ne sont jamais traduits (voir `choisir`).
const fr = {
  "app.sousTitre": "Entretien résidentiel",
  "langue.libelle": "Langue",
  "tg.titre": "Notifications Telegram",
  "tg.jeton": "Jeton du bot",
  "tg.jetonEnregistre": "Jeton enregistré (laisser vide pour le garder)",
  "tg.code": "Code de liaison :",
  "tg.codeAide": "(à envoyer au bot dans Telegram)",
  "tg.verifier": "Vérifier le bot",
  "tg.tester": "Tester l'envoi",
  "tg.liee": "Bot {bot} vérifié, conversation liée.",
  "tg.aLier":
    "Bot {bot} vérifié. Envoyez le code {code} au bot dans Telegram, puis relancez la vérification.",
  "tg.testEnvoye": "Message de test envoyé. Vérifiez Telegram.",
  "sv.titre": "Sauvegarde",
  "sv.jamais": "Aucune sauvegarde pour l'instant.",
  "sv.derniere": "Dernière sauvegarde : il y a {n} jour(s).",
  "sv.cadence": "Rappel de sauvegarde",
  "sv.jamaisRappel": "Jamais",
  "sv.tousLes": "Tous les {n} jours",
  "sv.rappel": "Il est temps de sauvegarder vos données.",
  "sv.exporterMaintenant": "Exporter maintenant",
  "sv.plusTard": "Plus tard",
  "sv.exporter": "Exporter une sauvegarde",
  "sv.restaurer": "Restaurer une sauvegarde",
  "sv.annuler": "Annuler",
  "sv.progression": "Progression",
  "sv.exporte": "Sauvegarde enregistrée : {fichier}",
  "sv.exportAnnule": "Export annulé : aucun fichier créé.",
  "sv.apercu":
    "Archive du {date} (Domio {version}) : {p} propriété(s), {r} réalisation(s), {ph} photo(s).",
  "sv.avertissement":
    "La restauration remplace toutes les données actuelles. Un export de sécurité est d'abord créé dans vos Documents.",
  "sv.confirmer": "Remplacer mes données",
  "sv.restaure": "Données restaurées. Export de sécurité : {fichier}",
  "pref.titre": "Préférences de notification",
  "pref.consentement": "Autoriser l'envoi de messages Telegram",
  "pref.cadence": "Cadence",
  "pref.quotidienne": "Quotidienne",
  "pref.hebdomadaire": "Hebdomadaire",
  "pref.heure": "Heure d'envoi",
  "pref.echec": "Préférences non enregistrées : stockage indisponible.",
  "pref.echecPlanif": "Planification Windows impossible : l'envoi automatique n'est pas actif.",
  "pr.titre": "Propriétés",
  "tb.titre": "Tableau de bord",
  "tb.active": "Propriété active",
  "tb.propriete": "Propriété",
  "tb.composants": "Composants",
  "tb.aFaire": "À faire",
  "tb.enRetard": "En retard",
  "tb.total": "Total",
  "pr.aucune": "Aucune propriété pour l'instant.",
  "pr.ajouter": "Ajouter une propriété",
  "pr.modifier": "Modifier",
  "pr.supprimer": "Supprimer",
  "pr.confirmer": "Confirmer la suppression de {nom}",
  "pr.annuler": "Annuler",
  "pr.enregistrer": "Enregistrer",
  "pr.nom": "Nom",
  "pr.type": "Type de logement",
  "pr.adresse": "Adresse",
  "pr.region": "Région administrative",
  "pr.annee": "Année de construction",
  "pr.superficie": "Superficie habitable (m²)",
  "pr.etages": "Étages",
  "pr.sousSol": "Sous-sol",
  "pr.terrain": "Terrain (m²)",
  "pr.notes": "Notes",
  "pr.nonPrecise": "Non précisé",
  "pr.type.maison": "Maison individuelle",
  "pr.type.jumelee": "Maison jumelée",
  "pr.type.rangee": "Maison en rangée",
  "pr.type.condo": "Condominium",
  "pr.sousSol.aucun": "Aucun",
  "pr.sousSol.non_fini": "Non fini",
  "pr.sousSol.fini": "Fini",
  "co.bouton": "Composants",
  "co.titre": "Composants de {nom}",
  "co.aucun": "Aucun composant pour l'instant.",
  "co.ajouter": "Ajouter un composant",
  "co.confirmer": "Confirmer la suppression du composant",
  "co.type": "Type de composant",
  "co.libelle": "Libellé",
  "co.description": "Description",
  "co.marque": "Marque",
  "co.modele": "Modèle",
  "co.installation": "Date d'installation",
  "co.remplacement": "Date de remplacement",
  "co.duree": "Durée de vie indicative (années)",
  "co.statut": "Statut",
  "co.prevu": "Remplacement prévu : {date}",
  "co.statut.en_service": "En service",
  "co.statut.a_remplacer": "À remplacer",
  "co.statut.remplace": "Remplacé",
  "dg.titre": "Documents et garantie",
  "dg.garantie.aucune": "Aucune garantie enregistrée.",
  "dg.garantie.active": "Garantie jusqu'au {date}",
  "dg.garantie.bientot": "Garantie : échéance proche, le {date}",
  "dg.garantie.expiree": "Garantie expirée depuis le {date}",
  "dg.garantie.fin": "Fin de garantie",
  "dg.garantie.debut": "Début de garantie",
  "dg.garantie.fournisseur": "Fournisseur ou garant",
  "dg.garantie.notes": "Conditions de garantie",
  "dg.garantie.enregistrer": "Enregistrer la garantie",
  "dg.garantie.retirer": "Retirer la garantie",
  "dg.aucun": "Aucun document.",
  "dg.ajouter": "Ajouter un document",
  "dg.ouvrir": "Ouvrir",
  "dg.supprimer": "Supprimer le document",
  "dg.confirmer": "Confirmer la suppression du document",
  "dg.stockage": "Stockage utilisé : {utilise} Mio sur {limite} Mio",
  "dg.alerte": "Stockage presque plein : supprimez des documents ou des photos avant d'en ajouter.",
  "co.resp": "Responsabilité",
  "co.resp.privative": "Privative",
  "co.resp.commune": "Commune",
  "co.resp.commune_restreinte": "Commune à usage restreint",
  "co.resp.a_verifier": "À vérifier",
  "co.alerteResp":
    "Responsabilité à vérifier ({n} composant(s)) : privative ou commune ? Confirmez-la selon votre déclaration de copropriété.",
  "co.regles": "Règles de copropriété de la propriété",
  "co.reglesAide": "Responsabilité attribuée par défaut aux nouveaux composants de ce type.",
  "co.regle.aucune": "Aucune règle (à vérifier)",
  "niv.titre": "Niveau de compétence",
  "nivj.obligatoire": "Obligatoire : exigée par un texte officiel ou une norme citée en source.",
  "nivj.recommandee":
    "Recommandée : bonne pratique d'un fabricant ou d'un organisme cité en source.",
  "nivj.facultative": "Facultative : confort ou prévention, sans exigence ni risque immédiat.",
  "nivj.sans_source": "Justification à vérifier : aucune source n'est liée à cette tâche.",
  "niv.debutant": "Débutant",
  "niv.intermediaire": "Intermédiaire",
  "niv.avance": "Avancé",
  "niv.pro_recommande": "Professionnel recommandé",
  "niv.pro_obligatoire": "Professionnel obligatoire",
  "niv.criteres": "Quand faire appel à un professionnel",
  "niv.guideBloque": "Mode guidé indisponible : cette tâche doit être confiée à un professionnel.",
  "pi.ouvrir": "Informations complémentaires",
  "pi.fermer": "Masquer les informations complémentaires",
  "pi.aide": "Facultatif : renseignez ce que vous savez, complétez plus tard.",
  "pi.progres": "{n} rubrique(s) renseignée(s) sur {total}",
  "pi.detail": "Type ou détails",
  "pi.annee": "Année d'installation ou de remplacement",
  "pi.notes": "Notes",
  "pi.enregistrer": "Enregistrer la rubrique",
  "pi.r.toiture": "Toiture",
  "pi.r.chauffage": "Chauffage",
  "pi.r.ventilation": "Ventilation",
  "pi.r.climatisation": "Climatisation",
  "pi.r.thermopompe": "Thermopompe",
  "pi.r.chauffe_eau": "Chauffe-eau",
  "pi.r.fenetres": "Fenêtres",
  "pi.r.sanitaires": "Installations sanitaires",
  "pi.r.exterieur": "Équipements extérieurs",
} as const;

export type Cle = keyof typeof fr;

const en: Record<Cle, string> = {
  "app.sousTitre": "Home maintenance",
  "langue.libelle": "Language",
  "tg.titre": "Telegram notifications",
  "tg.jeton": "Bot token",
  "tg.jetonEnregistre": "Token saved (leave empty to keep it)",
  "tg.code": "Link code:",
  "tg.codeAide": "(send it to the bot in Telegram)",
  "tg.verifier": "Check the bot",
  "tg.tester": "Send a test",
  "tg.liee": "Bot {bot} verified, conversation linked.",
  "tg.aLier": "Bot {bot} verified. Send the code {code} to the bot in Telegram, then check again.",
  "tg.testEnvoye": "Test message sent. Check Telegram.",
  "sv.titre": "Backup",
  "sv.jamais": "No backup yet.",
  "sv.derniere": "Last backup: {n} day(s) ago.",
  "sv.cadence": "Backup reminder",
  "sv.jamaisRappel": "Never",
  "sv.tousLes": "Every {n} days",
  "sv.rappel": "It is time to back up your data.",
  "sv.exporterMaintenant": "Export now",
  "sv.plusTard": "Later",
  "sv.exporter": "Export a backup",
  "sv.restaurer": "Restore a backup",
  "sv.annuler": "Cancel",
  "sv.progression": "Progress",
  "sv.exporte": "Backup saved: {fichier}",
  "sv.exportAnnule": "Export cancelled: no file created.",
  "sv.apercu":
    "Archive from {date} (Domio {version}): {p} propert(ies), {r} record(s), {ph} photo(s).",
  "sv.avertissement":
    "Restoring replaces all current data. A safety export is created first in your Documents folder.",
  "sv.confirmer": "Replace my data",
  "sv.restaure": "Data restored. Safety export: {fichier}",
  "pref.titre": "Notification preferences",
  "pref.consentement": "Allow sending Telegram messages",
  "pref.cadence": "Frequency",
  "pref.quotidienne": "Daily",
  "pref.hebdomadaire": "Weekly",
  "pref.heure": "Send time",
  "pref.echec": "Preferences not saved: storage unavailable.",
  "pref.echecPlanif": "Windows scheduling failed: automatic sending is not active.",
  "pr.titre": "Properties",
  "tb.titre": "Dashboard",
  "tb.active": "Active property",
  "tb.propriete": "Property",
  "tb.composants": "Components",
  "tb.aFaire": "To do",
  "tb.enRetard": "Overdue",
  "tb.total": "Total",
  "pr.aucune": "No property yet.",
  "pr.ajouter": "Add a property",
  "pr.modifier": "Edit",
  "pr.supprimer": "Delete",
  "pr.confirmer": "Confirm deletion of {nom}",
  "pr.annuler": "Cancel",
  "pr.enregistrer": "Save",
  "pr.nom": "Name",
  "pr.type": "Dwelling type",
  "pr.adresse": "Address",
  "pr.region": "Administrative region",
  "pr.annee": "Year built",
  "pr.superficie": "Living area (m²)",
  "pr.etages": "Floors",
  "pr.sousSol": "Basement",
  "pr.terrain": "Lot (m²)",
  "pr.notes": "Notes",
  "pr.nonPrecise": "Not specified",
  "pr.type.maison": "Detached house",
  "pr.type.jumelee": "Semi-detached house",
  "pr.type.rangee": "Row house",
  "pr.type.condo": "Condominium",
  "pr.sousSol.aucun": "None",
  "pr.sousSol.non_fini": "Unfinished",
  "pr.sousSol.fini": "Finished",
  "co.bouton": "Components",
  "co.titre": "Components of {nom}",
  "co.aucun": "No components yet.",
  "co.ajouter": "Add a component",
  "co.confirmer": "Confirm component deletion",
  "co.type": "Component type",
  "co.libelle": "Label",
  "co.description": "Description",
  "co.marque": "Brand",
  "co.modele": "Model",
  "co.installation": "Installation date",
  "co.remplacement": "Replacement date",
  "co.duree": "Indicative lifespan (years)",
  "co.statut": "Status",
  "co.prevu": "Replacement expected: {date}",
  "co.statut.en_service": "In service",
  "co.statut.a_remplacer": "To replace",
  "co.statut.remplace": "Replaced",
  "dg.titre": "Documents and warranty",
  "dg.garantie.aucune": "No warranty recorded.",
  "dg.garantie.active": "Warranty until {date}",
  "dg.garantie.bientot": "Warranty: expires soon, on {date}",
  "dg.garantie.expiree": "Warranty expired since {date}",
  "dg.garantie.fin": "Warranty end",
  "dg.garantie.debut": "Warranty start",
  "dg.garantie.fournisseur": "Provider or guarantor",
  "dg.garantie.notes": "Warranty terms",
  "dg.garantie.enregistrer": "Save warranty",
  "dg.garantie.retirer": "Remove warranty",
  "dg.aucun": "No documents.",
  "dg.ajouter": "Add a document",
  "dg.ouvrir": "Open",
  "dg.supprimer": "Delete document",
  "dg.confirmer": "Confirm document deletion",
  "dg.stockage": "Storage used: {utilise} MiB of {limite} MiB",
  "dg.alerte": "Storage almost full: delete documents or photos before adding more.",
  "co.resp": "Responsibility",
  "co.resp.privative": "Private",
  "co.resp.commune": "Common",
  "co.resp.commune_restreinte": "Restricted-use common",
  "co.resp.a_verifier": "To verify",
  "co.alerteResp":
    "Responsibility to verify ({n} component(s)): private or common? Confirm it against your condo declaration.",
  "co.regles": "Condo rules for this property",
  "co.reglesAide": "Responsibility given by default to new components of this type.",
  "co.regle.aucune": "No rule (to verify)",
  "niv.titre": "Skill level",
  "nivj.obligatoire": "Mandatory: required by an official text or standard cited as a source.",
  "nivj.recommandee": "Recommended: good practice from a manufacturer or body cited as a source.",
  "nivj.facultative": "Optional: comfort or prevention, with no requirement or immediate risk.",
  "nivj.sans_source": "Justification to verify: no source is linked to this task.",
  "niv.debutant": "Beginner",
  "niv.intermediaire": "Intermediate",
  "niv.avance": "Advanced",
  "niv.pro_recommande": "Professional recommended",
  "niv.pro_obligatoire": "Professional required",
  "niv.criteres": "When to call a professional",
  "niv.guideBloque": "Guided mode unavailable: this task must be handled by a professional.",
  "pi.ouvrir": "Additional information",
  "pi.fermer": "Hide additional information",
  "pi.aide": "Optional: fill in what you know, complete it later.",
  "pi.progres": "{n} of {total} section(s) filled in",
  "pi.detail": "Type or details",
  "pi.annee": "Year installed or replaced",
  "pi.notes": "Notes",
  "pi.enregistrer": "Save section",
  "pi.r.toiture": "Roof",
  "pi.r.chauffage": "Heating",
  "pi.r.ventilation": "Ventilation",
  "pi.r.climatisation": "Air conditioning",
  "pi.r.thermopompe": "Heat pump",
  "pi.r.chauffe_eau": "Water heater",
  "pi.r.fenetres": "Windows",
  "pi.r.sanitaires": "Plumbing fixtures",
  "pi.r.exterieur": "Outdoor equipment",
};

const dictionnaires: Record<Langue, Record<Cle, string>> = { fr, en };

export const traduire = (langue: Langue, cle: Cle, vars: Record<string, string> = {}) =>
  dictionnaires[langue][cle].replace(/\{(\w+)\}/g, (m, k: string) => vars[k] ?? m);

/** Contenu métier : la traduction demandée, sinon l'autre langue plutôt que rien. */
export function choisir<T>(traductions: Partial<Record<Langue, T>>, langue: Langue): T | undefined {
  return traductions[langue] ?? traductions[langue === "fr" ? "en" : "fr"];
}

const CLE_STOCKAGE = "domio.langue";
const estLangue = (v: unknown): v is Langue => LANGUES.includes(v as Langue);

function langueInitiale(): Langue {
  try {
    const memorisee = localStorage.getItem(CLE_STOCKAGE);
    if (estLangue(memorisee)) return memorisee;
  } catch {
    // stockage indisponible : on retombe sur la langue du système
  }
  return navigator.language.toLowerCase().startsWith("en") ? "en" : "fr";
}

type Contexte = {
  langue: Langue;
  setLangue: (l: Langue) => void;
  t: (cle: Cle, vars?: Record<string, string>) => string;
};
const I18n = createContext<Contexte | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [langue, setLangueEtat] = useState<Langue>(langueInitiale);
  const setLangue = useCallback((l: Langue) => {
    setLangueEtat(l);
    // shortcut: localStorage faute de commande Tauri sur la table `preference` ; la migrer quand elle sera exposée.
    try {
      localStorage.setItem(CLE_STOCKAGE, l);
    } catch {
      // non persistée : la langue reste valable pour la session
    }
    document.documentElement.lang = l;
  }, []);
  const valeur = useMemo<Contexte>(
    () => ({ langue, setLangue, t: (cle, vars) => traduire(langue, cle, vars) }),
    [langue, setLangue],
  );
  return <I18n.Provider value={valeur}>{children}</I18n.Provider>;
}

export function useI18n(): Contexte {
  const c = useContext(I18n);
  if (!c) throw new Error("useI18n hors de I18nProvider");
  return c;
}
