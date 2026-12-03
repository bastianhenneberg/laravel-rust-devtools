/** Every text the panel shows or reads out, in German and English. */
export interface Texts {
    title: string;
    language: string;
    theme: string;
    system: string;
    light: string;
    dark: string;
    nothingYet: string;
    nothingYetHint: string;
}

export type Lang = 'de' | 'en';

export const TEXTS: Record<Lang, Texts> = {
    en: {
        title: 'Developer tools',
        language: 'Language',
        theme: 'Appearance',
        system: 'As the system',
        light: 'Light',
        dark: 'Dark',
        nothingYet: 'No trace yet',
        nothingYetHint: 'Requests, jobs and commands of the application appear here as they run.',
    },
    de: {
        title: 'Entwicklerwerkzeuge',
        language: 'Sprache',
        theme: 'Darstellung',
        system: 'Wie das System',
        light: 'Hell',
        dark: 'Dunkel',
        nothingYet: 'Noch kein Trace',
        nothingYetHint: 'Anfragen, Jobs und Befehle der Anwendung erscheinen hier, sobald sie laufen.',
    },
};
