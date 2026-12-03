/** Every text the launcher shows or reads out, in German and English. */
interface Texts {
    lang: string;
    toolbar: string;
    open: string;
    close: string;
    panel: string;
    resize: string;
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
    open: 'Open the developer tools',
    close: 'Close the developer tools',
    panel: 'Developer tools',
    resize: 'Height of the developer tools: drag, or use the arrow keys',
    collapse: 'Collapse the developer tools',
    expand: 'Expand the developer tools',
    help: 'Click to open. Drag to move. Arrow keys move it to an edge. Shift+Alt+D hides it.',
    pending: 'Waiting for the trace',
    status: (status) => `Status ${status}`,
    queries: (count) => `${count} ${count === 1 ? 'query' : 'queries'}`,
    more: (count) => `${count} more ${count === 1 ? 'request' : 'requests'} since the page loaded`,
    serverError: 'Server error',
    logs: (count) => `${count} ${count === 1 ? 'log line' : 'log lines'} at Warning or above`,
    repeated: (count) => `${count} ${count === 1 ? 'query' : 'queries'} ran more than once`,
};

const german: Texts = {
    lang: 'de',
    toolbar: 'Entwicklerwerkzeuge',
    open: 'Entwicklerwerkzeuge öffnen',
    close: 'Entwicklerwerkzeuge schließen',
    panel: 'Entwicklerwerkzeuge',
    resize: 'Höhe der Entwicklerwerkzeuge: ziehen oder Pfeiltasten',
    collapse: 'Entwicklerwerkzeuge einklappen',
    expand: 'Entwicklerwerkzeuge ausklappen',
    help: 'Klicken öffnet sie. Ziehen verschiebt sie. Pfeiltasten schieben sie an einen Rand. Umschalt+Alt+D blendet sie aus.',
    pending: 'Warte auf den Trace',
    status: (status) => `Status ${status}`,
    queries: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'}`,
    more: (count) => `${count} ${count === 1 ? 'weitere Anfrage' : 'weitere Anfragen'} seit dem Laden der Seite`,
    serverError: 'Serverfehler',
    logs: (count) => `${count} ${count === 1 ? 'Log-Zeile' : 'Log-Zeilen'} ab Warnung`,
    repeated: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'} mehrfach ausgeführt`,
};

/** The texts in the page's language, else the browser's: German for German, English otherwise. */
export function texts(): Texts {
    const lang = document.documentElement.lang || navigator.language;

    return lang.toLowerCase().startsWith('de') ? german : english;
}
