import type { TraceKind } from './api';
import type { Boundary } from './analysis';
import type { Level, SpanKind } from './trace';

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
    loginHint: string;
    login: string;
    failed: string;
    notCleared: string;
    retry: string;
    status: (status: number) => string;
    failedWork: string;
    duration: string;
    queries: (count: number) => string;
    warnings: (count: number) => string;
    repeated: (count: number) => string;
    started: string;
    views: string;
    overview: string;
    timeline: string;
    loading: string;
    missing: string;
    loadFailed: string;
    spanKind: Record<SpanKind, string>;
    spanKinds: (kind: SpanKind, count: number) => string;
    level: Record<Level, string>;
    ran: string;
    nothingRan: string;
    written: string;
    nothingWritten: string;
    leftOut: (spans: number, logs: number) => string;
    stillOpen: (count: number) => string;
    broken: (count: number) => string;
    workFields: string;
    fields: string;
    noFields: string;
    logs: string;
    openSpan: string;
    spanLabel: (name: string, kind: string, start: string, duration: string) => string;
    details: string;
    closeDetails: string;
    kindLabel: string;
    target: string;
    startedAfter: string;
    parent: string;
    workItself: string;
    openHint: string;
    failedSpan: string;
    linesHere: string;
    shortened: (count: number) => string;
    sql: string;
    logView: string;
    more: string;
    errors: string;
    showInTimeline: (name: string) => string;
    uncovered: (outside: string, work: string) => string;
    queryOrder: string;
    inOrder: string;
    byStatement: string;
    sqlSummary: (count: number, time: string) => string;
    repeatedStatements: (count: number) => string;
    slowQueries: (count: number) => string;
    nPlusOne: (count: number, parent: string | null) => string;
    runs: (count: number) => string;
    slow: string;
    boundary: Record<Boundary, string>;
    inTransaction: string;
    errorType: string;
    noQueries: string;
    total: (time: string) => string;
    levels: string;
    searchLogs: string;
    noLogs: string;
    noLogsMatch: string;
    inSpan: string;
    nothingFailed: string;
    workFailed: string;
    workFailedStatus: (status: number) => string;
    failedSpans: string;
    errorLines: string;
    maskedHint: string;
    nothingMore: string;
    eventsHint: string;
    notShown: (count: number) => string;
    markdownCut: (limit: string) => string;
    warnLines: string;
    copyForAi: string;
    copied: string;
    copyFailed: string;
    exportJson: string;
}

export type Lang = 'de' | 'en';

export const TEXTS: Record<Lang, Texts> = {
    en: {
        title: 'Developer tools',
        language: 'Language',
        theme: 'Appearance',
        system: 'System',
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
        deniedHint: 'This browser no longer has access to the developer tools.',
        loginHint: 'If its login expired, you can log in again with the key.',
        login: 'Log in',
        failed: 'The history couldn’t be loaded.',
        notCleared: 'The history couldn’t be cleared.',
        retry: 'Try again',
        status: (status) => `Status ${status}`,
        failedWork: 'Failed',
        duration: 'Duration',
        queries: (count) => `${count} ${count === 1 ? 'query' : 'queries'}`,
        warnings: (count) => `${count} ${count === 1 ? 'log line' : 'log lines'} at Warning or above`,
        repeated: (count) => `${count} ${count === 1 ? 'query' : 'queries'} ran more than once`,
        started: 'Started',
        views: 'Views of the trace',
        overview: 'Overview',
        timeline: 'Timeline',
        loading: 'Loading the trace…',
        missing: 'This trace is no longer in the history.',
        loadFailed: 'The trace couldn’t be loaded.',
        spanKind: {
            query: 'Query',
            cache: 'Cache',
            redis: 'Redis',
            http: 'Outgoing HTTP',
            mail: 'Mail',
            sms: 'SMS',
            work: 'Nested work',
            other: 'Other',
        },
        spanKinds: (kind, count) =>
            ({
                query: `${count} ${count === 1 ? 'query' : 'queries'}`,
                cache: `${count} cache ${count === 1 ? 'operation' : 'operations'}`,
                redis: `${count} Redis ${count === 1 ? 'command' : 'commands'}`,
                http: `${count} outgoing HTTP ${count === 1 ? 'request' : 'requests'}`,
                mail: `${count} ${count === 1 ? 'mail' : 'mails'}`,
                sms: `${count} SMS`,
                work: `${count} nested ${count === 1 ? 'unit' : 'units'} of work`,
                other: `${count} other ${count === 1 ? 'span' : 'spans'}`,
            })[kind],
        level: { debug: 'Debug', info: 'Info', warn: 'Warning', error: 'Error' },
        ran: 'What ran',
        nothingRan: 'No span was recorded inside the work.',
        written: 'What was logged',
        nothingWritten: 'No log line was written.',
        leftOut: (spans, logs) =>
            `To stay within its limits, the trace left out ${spans} ${spans === 1 ? 'span' : 'spans'} and ${logs} log ${logs === 1 ? 'line' : 'lines'}.`,
        stillOpen: (count) =>
            `${count} ${count === 1 ? 'span was' : 'spans were'} still open when the work ended: ${count === 1 ? 'its' : 'their'} duration runs only until ${count === 1 ? 'it was' : 'they were'} last left.`,
        broken: (count) =>
            `${count} ${count === 1 ? 'reference' : 'references'} in this trace pointed to no span before ${count === 1 ? 'it' : 'them'}; what ${count === 1 ? 'it' : 'they'} belonged to is shown as part of the work itself.`,
        workFields: 'Fields of the work',
        fields: 'Fields',
        noFields: 'No fields.',
        logs: 'Log lines',
        openSpan: 'still open',
        spanLabel: (name, kind, start, duration) => `${name}, ${kind}, after ${start}, ${duration}`,
        details: 'Span',
        closeDetails: 'Close the span',
        kindLabel: 'Kind',
        target: 'Target',
        startedAfter: 'Started after',
        parent: 'Parent span',
        workItself: 'None, directly in the work',
        openHint: 'The span was still open when the work ended; its duration runs only until it was last left.',
        failedSpan: 'Ended in an error',
        linesHere: 'Log lines in this span',
        shortened: (count) => `… ${count} more characters`,
        sql: 'SQL',
        logView: 'Logs',
        more: 'More',
        errors: 'Errors',
        showInTimeline: (name) => `Show ${name} in the timeline`,
        uncovered: (outside, work) =>
            `${outside} of ${work} ran outside every span: time nothing recorded, such as hashing a password or waiting on a lock.`,
        queryOrder: 'Order of the queries',
        inOrder: 'In order',
        byStatement: 'By statement',
        sqlSummary: (count, time) => `${count} ${count === 1 ? 'query' : 'queries'}, ${time} in all`,
        repeatedStatements: (count) => `${count} ${count === 1 ? 'statement' : 'statements'} ran more than once`,
        slowQueries: (count) => `${count} slow`,
        nPlusOne: (count, parent) =>
            `The same query ran ${count} times ${parent === null ? 'in the work itself' : `inside ${parent}`}: perhaps once per row or call, where one query for all of them would do.`,
        runs: (count) => (count === 1 ? 'ran once' : `ran ${count} times`),
        slow: 'slow',
        boundary: {
            begin: 'Transaction began',
            commit: 'Transaction committed',
            rollback: 'Transaction rolled back',
            savepoint: 'Savepoint set',
            release: 'Savepoint released',
        },
        inTransaction: 'in a transaction',
        errorType: 'Error type',
        noQueries: 'The work ran no query.',
        total: (time) => `${time} in all`,
        levels: 'Levels shown',
        searchLogs: 'Search the log lines',
        noLogs: 'No log line was written.',
        noLogsMatch: 'No log line matches the filter.',
        inSpan: 'In',
        nothingFailed: 'Nothing failed.',
        workFailed: 'The work itself failed.',
        workFailedStatus: (status) => `The work itself failed with status ${status}.`,
        failedSpans: 'Spans that failed',
        errorLines: 'Log lines at Error',
        maskedHint:
            'What the framework’s errors say is recorded as [masked], since it may quote a value. DEVTOOLS_ERROR_TEXT=true records it.',
        nothingMore: 'Nothing else ran: no outgoing HTTP, cache, Redis, mail, SMS or nested work.',
        eventsHint:
            'Events don’t make spans in Laravel for Rust: they appear here only when the application logs or instruments them.',
        notShown: (count) => `… and ${count} more`,
        markdownCut: (limit) =>
            `The Markdown is cut here, at ${limit} characters. Export the trace as JSON for all of it.`,
        warnLines: 'Log lines at Warning or above',
        copyForAi: 'Copy for AI',
        copied: 'Copied as Markdown',
        copyFailed: 'The browser didn’t let the panel copy, as over plain HTTP. Export the trace instead.',
        exportJson: 'Export as JSON',
    },
    de: {
        title: 'Entwicklerwerkzeuge',
        language: 'Sprache',
        theme: 'Darstellung',
        system: 'System',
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
        deniedHint: 'Dieser Browser hat keinen Zugang mehr zu den Entwicklerwerkzeugen.',
        loginHint: 'Ist die Anmeldung abgelaufen, kannst du dich mit dem Schlüssel neu anmelden.',
        login: 'Anmelden',
        failed: 'Der Verlauf ließ sich nicht laden.',
        notCleared: 'Der Verlauf ließ sich nicht leeren.',
        retry: 'Erneut versuchen',
        status: (status) => `Status ${status}`,
        failedWork: 'Fehlgeschlagen',
        duration: 'Dauer',
        queries: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'}`,
        warnings: (count) => `${count} ${count === 1 ? 'Log-Zeile' : 'Log-Zeilen'} ab Warnung`,
        repeated: (count) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'} mehrfach ausgeführt`,
        started: 'Gestartet',
        views: 'Ansichten des Traces',
        overview: 'Übersicht',
        timeline: 'Zeitleiste',
        loading: 'Der Trace wird geladen …',
        missing: 'Dieser Trace ist nicht mehr im Verlauf.',
        loadFailed: 'Der Trace ließ sich nicht laden.',
        spanKind: {
            query: 'Abfrage',
            cache: 'Cache',
            redis: 'Redis',
            http: 'Ausgehendes HTTP',
            mail: 'Mail',
            sms: 'SMS',
            work: 'Eingebettete Arbeit',
            other: 'Sonstiges',
        },
        spanKinds: (kind, count) =>
            ({
                query: `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'}`,
                cache: `${count} ${count === 1 ? 'Cache-Zugriff' : 'Cache-Zugriffe'}`,
                redis: `${count} Redis-${count === 1 ? 'Befehl' : 'Befehle'}`,
                http: `${count} ${count === 1 ? 'ausgehende HTTP-Anfrage' : 'ausgehende HTTP-Anfragen'}`,
                mail: `${count} ${count === 1 ? 'Mail' : 'Mails'}`,
                sms: `${count} SMS`,
                work: `${count} ${count === 1 ? 'eingebettete Arbeit' : 'eingebettete Arbeiten'}`,
                other: `${count} ${count === 1 ? 'sonstiger Span' : 'sonstige Spans'}`,
            })[kind],
        level: { debug: 'Debug', info: 'Info', warn: 'Warnung', error: 'Fehler' },
        ran: 'Was lief',
        nothingRan: 'In der Arbeit wurde kein Span aufgezeichnet.',
        written: 'Was geloggt wurde',
        nothingWritten: 'Es wurde keine Log-Zeile geschrieben.',
        leftOut: (spans, logs) =>
            `Um in seinen Grenzen zu bleiben, ließ der Trace ${spans} ${spans === 1 ? 'Span' : 'Spans'} und ${logs} ${logs === 1 ? 'Log-Zeile' : 'Log-Zeilen'} aus.`,
        stillOpen: (count) =>
            `${count} ${count === 1 ? 'Span war' : 'Spans waren'} noch offen, als die Arbeit endete: Die Dauer reicht nur bis zum letzten Verlassen.`,
        broken: (count) =>
            `${count} ${count === 1 ? 'Verweis' : 'Verweise'} in diesem Trace ${count === 1 ? 'zeigte' : 'zeigten'} auf keinen früheren Span; was dazugehörte, steht bei der Arbeit selbst.`,
        workFields: 'Felder der Arbeit',
        fields: 'Felder',
        noFields: 'Keine Felder.',
        logs: 'Log-Zeilen',
        openSpan: 'noch offen',
        spanLabel: (name, kind, start, duration) => `${name}, ${kind}, nach ${start}, ${duration}`,
        details: 'Span',
        closeDetails: 'Span schließen',
        kindLabel: 'Art',
        target: 'Target',
        startedAfter: 'Gestartet nach',
        parent: 'Eltern-Span',
        workItself: 'Keiner, direkt in der Arbeit',
        openHint: 'Der Span war noch offen, als die Arbeit endete; seine Dauer reicht nur bis zum letzten Verlassen.',
        failedSpan: 'Endete mit einem Fehler',
        linesHere: 'Log-Zeilen in diesem Span',
        shortened: (count) => `… ${count} weitere Zeichen`,
        sql: 'SQL',
        logView: 'Logs',
        more: 'Weitere',
        errors: 'Fehler',
        showInTimeline: (name) => `${name} in der Zeitleiste zeigen`,
        uncovered: (outside, work) =>
            `${outside} von ${work} liefen außerhalb jedes Spans: Zeit, in der nichts aufgezeichnet wurde, etwa das Hashen eines Passworts oder das Warten auf eine Sperre.`,
        queryOrder: 'Reihenfolge der Abfragen',
        inOrder: 'Der Reihe nach',
        byStatement: 'Nach Anweisung',
        sqlSummary: (count, time) => `${count} ${count === 1 ? 'Abfrage' : 'Abfragen'}, zusammen ${time}`,
        repeatedStatements: (count) => `${count} ${count === 1 ? 'Anweisung' : 'Anweisungen'} mehrfach ausgeführt`,
        slowQueries: (count) => `${count} langsam`,
        nPlusOne: (count, parent) =>
            `Dieselbe Abfrage lief ${count}-mal ${parent === null ? 'in der Arbeit selbst' : `in ${parent}`}: vielleicht einmal je Zeile oder Aufruf, wo eine Abfrage für alle reichen würde.`,
        runs: (count) => (count === 1 ? 'einmal ausgeführt' : `${count}-mal ausgeführt`),
        slow: 'langsam',
        boundary: {
            begin: 'Transaktion begonnen',
            commit: 'Transaktion festgeschrieben',
            rollback: 'Transaktion zurückgerollt',
            savepoint: 'Sicherungspunkt gesetzt',
            release: 'Sicherungspunkt freigegeben',
        },
        inTransaction: 'in einer Transaktion',
        errorType: 'Fehlerart',
        noQueries: 'Die Arbeit lief ohne Abfrage.',
        total: (time) => `zusammen ${time}`,
        levels: 'Gezeigte Stufen',
        searchLogs: 'Log-Zeilen durchsuchen',
        noLogs: 'Es wurde keine Log-Zeile geschrieben.',
        noLogsMatch: 'Keine Log-Zeile passt zum Filter.',
        inSpan: 'In',
        nothingFailed: 'Nichts ist fehlgeschlagen.',
        workFailed: 'Die Arbeit selbst ist fehlgeschlagen.',
        workFailedStatus: (status) => `Die Arbeit selbst ist mit Status ${status} fehlgeschlagen.`,
        failedSpans: 'Fehlgeschlagene Spans',
        errorLines: 'Log-Zeilen der Stufe Fehler',
        maskedHint:
            'Was die Fehler des Frameworks sagen, steht als [masked] da, weil es einen Wert zitieren kann. DEVTOOLS_ERROR_TEXT=true zeichnet es auf.',
        nothingMore:
            'Sonst lief nichts: kein ausgehendes HTTP, kein Cache, kein Redis, keine Mail, keine SMS und keine eingebettete Arbeit.',
        eventsHint:
            'Ereignisse erzeugen in Laravel for Rust keine Spans: Sie erscheinen hier nur, wenn die Anwendung sie loggt oder instrumentiert.',
        notShown: (count) => `… und ${count} weitere`,
        markdownCut: (limit) =>
            `Das Markdown ist hier gekürzt, bei ${limit} Zeichen. Für alles den Trace als JSON exportieren.`,
        warnLines: 'Log-Zeilen ab Warnung',
        copyForAi: 'Für KI kopieren',
        copied: 'Als Markdown kopiert',
        copyFailed:
            'Der Browser ließ das Panel nicht kopieren, etwa über einfaches HTTP. Exportiere den Trace stattdessen.',
        exportJson: 'Als JSON exportieren',
    },
};
