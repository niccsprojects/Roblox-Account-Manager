import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import enCommon from "../locales/en/common.json";

export const SUPPORTED_LANGUAGES = ["en", "de"] as const;
export type SupportedLanguage = (typeof SUPPORTED_LANGUAGES)[number];
export const DEFAULT_LANGUAGE: SupportedLanguage = "en";

export function normalizeLanguage(input?: string | null): SupportedLanguage {
  if (!input) return DEFAULT_LANGUAGE;
  const candidate = input.toLowerCase().trim();
  if (candidate.startsWith("de")) return "de";
  return "en";
}

void i18n
  .use(initReactI18next)
  .init({
    resources: {
      en: { translation: enCommon },
    },
    lng: DEFAULT_LANGUAGE,
    fallbackLng: DEFAULT_LANGUAGE,
    supportedLngs: [...SUPPORTED_LANGUAGES],
    defaultNS: "translation",
    ns: ["translation"],
    interpolation: {
      escapeValue: false,
    },
    keySeparator: false,
    nsSeparator: false,
    returnNull: false,
    returnEmptyString: false,
    react: {
      useSuspense: false,
    },
  });

let latestLanguage = 0;

export async function setLanguage(input?: string | null): Promise<void> {
  const language = normalizeLanguage(input);
  const request = ++latestLanguage;
  if (language === "de" && !i18n.hasResourceBundle("de", "translation")) {
    const { default: de } = await import("../locales/de/common.json");
    i18n.addResourceBundle("de", "translation", de);
  }
  if (request === latestLanguage) await i18n.changeLanguage(language);
}

export default i18n;
