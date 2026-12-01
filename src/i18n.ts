import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en.json";

// Comme pour Octopus : le français est la langue source. Les textes sont écrits en français dans le code
// et servent de clés ; `locales/en.json` donne leur traduction anglaise. Le français n'a pas de fichier.
// La langue suit celle du Mac, ou celle choisie dans les réglages (appliquée par `app/settings.ts`, sans relancer).
const systemLanguage = navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en";

void i18n.use(initReactI18next).init({
  resources: { en: { translation: en } },
  lng: systemLanguage,
  fallbackLng: false,
  keySeparator: false,
  nsSeparator: false,
  interpolation: { escapeValue: false },
  returnEmptyString: false,
});

export default i18n;
