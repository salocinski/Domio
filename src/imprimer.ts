/** Ouvre la fenêtre d'impression ; le titre du document y sert de nom de fichier PDF proposé (DOM-108). */
export function imprimer(titre: string, apres: () => void) {
  const avant = document.title;
  document.title = titre;
  window.addEventListener(
    "afterprint",
    () => {
      document.title = avant;
      apres();
    },
    { once: true },
  );
  window.print();
}
