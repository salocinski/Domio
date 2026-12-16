// Forme d'un jeton BotFather : identifiant numérique, deux-points, secret de 30 caractères ou plus.
// Contrôle de forme à la frontière uniquement ; la validité réelle est vérifiée auprès de Telegram.
const FORME = /^\d{5,}:[A-Za-z0-9_-]{30,}$/;

export const jetonValide = (jeton: string): boolean => FORME.test(jeton.trim());
