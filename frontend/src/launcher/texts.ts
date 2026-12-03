/** Every text the launcher shows or reads out, in German and English. */
export interface Texts {
    lang: string;
    toolbar: string;
    collapse: string;
    expand: string;
    help: string;
    pending: string;
    status: (status: number) => string;
    queries: (count: number) => string;
    more: (count: number) => string;
    serverError: string;
    logs: (count: number) => string;
    repeated: (count: number) => string;
}

const english: Texts = {
    lang: 'en',
    toolbar: 'Developer tools',
    collapse: 'Collapse the developer tools',
    expand: 'Expand the developer tools',
    help: 'Drag to move. Arrow keys move it to an edge. Shift+Alt+D hides it.',
    pending: 'Waiting for the trace',
    status: (status) => `Status ${status}`,
    queries: (count) => `${count} ${count === 1 ? 'query' : 'queries'}`,
    more: (count) => `${count} more ${count === 1 ? 'request' : 'requests'} since the page loaded`,
    serverError: 'Server error',
    logs: (count) => `${count} ${count === 1 ? 'log line' : 'log lines'} at warn or above`,
    repeated: (count) => `${count} ${count === 1 ? 'query' : 'queries'} ran more than once`,
};

const german: Texts = {
    lang: 'de',
    toolbar: 'Entwicklerwerkzeuge',
    collapse: 'Entwicklerwerkzeuge einklappen',
    expand: 'Entwicklerwerkzeuge ausklappen',
    help: 'Ziehen verschiebt sie. Pfeiltasten schieben sie an einen Rand. Shift+Alt+D blendet sie aus.',
    pending: 'Warte auf den Trace',
    status: (status) => `Status ${status}`,
    queries: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'}`,
    more: (count) => `${count} ${count === 1 ? 'weitere Anfrage' : 'weitere Anfragen'} seit dem Laden der Seite`,
    serverError: 'Serverfehler',
    logs: (count) => `${count} ${count === 1 ? 'Log-Zeile' : 'Log-Zeilen'} ab warn`,
    repeated: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'} mehrfach ausgeführt`,
};

/** The texts in the page's language, else the browser's: German for German, English otherwise. */
export function texts(): Texts {
    const lang = document.documentElement.lang || navigator.language;

    return lang.toLowerCase().startsWith('de') ? german : english;
}
