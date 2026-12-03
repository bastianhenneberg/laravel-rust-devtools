import type { TraceKind } from './api';

/** Every text the panel shows or reads out, in German and English. */
export interface Texts {
    title: string;
    language: string;
    theme: string;
    system: string;
    light: string;
    dark: string;
    close: string;
    history: string;
    kinds: Record<TraceKind | 'all', string>;
    kind: Record<TraceKind, string>;
    search: string;
    hintsOnly: string;
    refresh: string;
    clear: string;
    clearTitle: string;
    clearText: string;
    cancel: string;
    clearConfirm: string;
    nothingYet: string;
    nothingYetHint: string;
    noMatch: string;
    choose: string;
    back: string;
    denied: string;
    deniedHint: string;
    login: string;
    failed: string;
    retry: string;
    status: (status: number) => string;
    failedWork: string;
    duration: string;
    queries: (count: number) => string;
    warnings: (count: number) => string;
    repeated: (count: number) => string;
    started: string;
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
        close: 'Close',
        history: 'History',
        kinds: {
            all: 'All kinds',
            request: 'Requests',
            command: 'Commands',
            job: 'Jobs',
            scheduled_task: 'Scheduled tasks',
            workflow: 'Workflows',
            tick: 'Ticks',
        },
        kind: {
            request: 'Request',
            command: 'Command',
            job: 'Job',
            scheduled_task: 'Scheduled task',
            workflow: 'Workflow',
            tick: 'Tick',
        },
        search: 'Search traces',
        hintsOnly: 'Only with hints',
        refresh: 'Refresh',
        clear: 'Clear history',
        clearTitle: 'Clear the history?',
        clearText: 'Every recorded trace is deleted, from all of the application’s processes.',
        cancel: 'Cancel',
        clearConfirm: 'Clear',
        nothingYet: 'No trace yet',
        nothingYetHint: 'Requests, jobs and commands of the application appear here as they run.',
        noMatch: 'No trace matches the filter.',
        choose: 'Choose a trace from the history.',
        back: 'Back to the history',
        denied: 'No access any more',
        deniedHint:
            'The developer tools no longer let this browser in, for instance because its login expired. If they have a key, log in again.',
        login: 'Log in',
        failed: 'The history couldn’t be loaded.',
        retry: 'Try again',
        status: (status) => `Status ${status}`,
        failedWork: 'Failed',
        duration: 'Duration',
        queries: (count) => `${count} ${count === 1 ? 'query' : 'queries'}`,
        warnings: (count) => `${count} ${count === 1 ? 'log line' : 'log lines'} at warn or above`,
        repeated: (count) => `${count} ${count === 1 ? 'query' : 'queries'} ran more than once`,
        started: 'Started',
    },
    de: {
        title: 'Entwicklerwerkzeuge',
        language: 'Sprache',
        theme: 'Darstellung',
        system: 'Wie das System',
        light: 'Hell',
        dark: 'Dunkel',
        close: 'Schließen',
        history: 'Verlauf',
        kinds: {
            all: 'Alle Arten',
            request: 'Anfragen',
            command: 'Befehle',
            job: 'Jobs',
            scheduled_task: 'Geplante Aufgaben',
            workflow: 'Workflows',
            tick: 'Ticks',
        },
        kind: {
            request: 'Anfrage',
            command: 'Befehl',
            job: 'Job',
            scheduled_task: 'Geplante Aufgabe',
            workflow: 'Workflow',
            tick: 'Tick',
        },
        search: 'Traces durchsuchen',
        hintsOnly: 'Nur mit Hinweisen',
        refresh: 'Aktualisieren',
        clear: 'Verlauf leeren',
        clearTitle: 'Verlauf leeren?',
        clearText: 'Alle aufgezeichneten Traces werden gelöscht, aus allen Prozessen der Anwendung.',
        cancel: 'Abbrechen',
        clearConfirm: 'Leeren',
        nothingYet: 'Noch kein Trace',
        nothingYetHint: 'Anfragen, Jobs und Befehle der Anwendung erscheinen hier, sobald sie laufen.',
        noMatch: 'Kein Trace passt zum Filter.',
        choose: 'Wähle einen Trace aus dem Verlauf.',
        back: 'Zurück zum Verlauf',
        denied: 'Kein Zugang mehr',
        deniedHint:
            'Die Entwicklerwerkzeuge lassen diesen Browser nicht mehr ein, etwa weil die Anmeldung abgelaufen ist. Haben sie einen Schlüssel, melde dich neu an.',
        login: 'Anmelden',
        failed: 'Der Verlauf ließ sich nicht laden.',
        retry: 'Erneut versuchen',
        status: (status) => `Status ${status}`,
        failedWork: 'Fehlgeschlagen',
        duration: 'Dauer',
        queries: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'}`,
        warnings: (count) => `${count} ${count === 1 ? 'Log-Zeile' : 'Log-Zeilen'} ab warn`,
        repeated: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'} mehrfach ausgeführt`,
        started: 'Gestartet',
    },
};
