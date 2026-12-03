import { CircleAlertIcon, LockIcon, MonitorIcon, MoonIcon, SunIcon, XIcon } from 'lucide-react';
import { useState } from 'react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Empty, EmptyDescription, EmptyHeader } from '@/components/ui/empty';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { useHistory } from './history';
import { useLauncher } from './launcher';
import { cn } from '@/lib/utils';
import { useSettings, type Theme } from './settings';
import { TEXTS, type Lang } from './texts';
import { HistoryList } from './views/HistoryList';
import { TraceView, type View } from './views/TraceView';

/** Whether the application has a key, and so a login page: its page says so, since a browser no longer let in can't ask. */
const LOGIN = document.getElementById('root')?.dataset.login === 'true';

const THEMES = [
    { value: 'system', icon: MonitorIcon },
    { value: 'light', icon: SunIcon },
    { value: 'dark', icon: MoonIcon },
] as const;

export function App() {
    const [settings, change] = useSettings();
    const texts = TEXTS[settings.lang];
    const launcher = useLauncher();
    const history = useHistory(launcher.open, launcher.trace);
    const [chosen, setChosen] = useState<{ id: string; seen: number } | null>(null);
    // A narrow panel shows the list or one trace; a wide one both side by side.
    const [reading, setReading] = useState(false);
    const [view, setView] = useState<View>('overview');

    // The pill's newest trace is selected until one is chosen in the list, and again with the next.
    const selected =
        chosen && (!launcher.trace || chosen.seen >= launcher.trace.seen) ? chosen.id : (launcher.trace?.id ?? null);
    const trace = history.traces.find((candidate) => candidate.id === selected) ?? null;

    return (
        <div className="flex h-dvh flex-col">
            <header className="flex items-center gap-3 border-b px-3 py-2">
                <svg viewBox="0 0 12 12" aria-hidden="true" className="size-3 fill-current">
                    <path d="M6 0 12 6 6 12 0 6Z" />
                </svg>
                <h1 className="truncate text-sm font-semibold">
                    {/* A narrow screen shows the short name; a screen reader always reads the full one. */}
                    <span aria-hidden="true" className="sm:hidden">
                        DevTools
                    </span>
                    <span className="max-sm:sr-only">{texts.title}</span>
                </h1>
                <div className="ml-auto flex items-center gap-2">
                    <ToggleGroup
                        type="single"
                        size="sm"
                        variant="outline"
                        value={settings.lang}
                        onValueChange={(lang) => lang && change({ lang: lang as Lang })}
                        aria-label={texts.language}
                    >
                        <ToggleGroupItem value="de" lang="de" aria-label="Deutsch">
                            DE
                        </ToggleGroupItem>
                        <ToggleGroupItem value="en" lang="en" aria-label="English">
                            EN
                        </ToggleGroupItem>
                    </ToggleGroup>
                    <ToggleGroup
                        type="single"
                        size="sm"
                        variant="outline"
                        value={settings.theme}
                        onValueChange={(theme) => theme && change({ theme: theme as Theme })}
                        aria-label={texts.theme}
                    >
                        {THEMES.map(({ value, icon: Icon }) => (
                            <ToggleGroupItem key={value} value={value} aria-label={texts[value]} title={texts[value]}>
                                <Icon />
                            </ToggleGroupItem>
                        ))}
                    </ToggleGroup>
                    {launcher.framed && (
                        <Button
                            variant="ghost"
                            size="icon-sm"
                            onClick={launcher.close}
                            aria-label={texts.close}
                            title={texts.close}
                        >
                            <XIcon />
                        </Button>
                    )}
                </div>
            </header>
            {history.failure === 'denied' ? (
                <main className="flex flex-1 items-start justify-center overflow-auto p-4">
                    <Alert className="max-w-lg">
                        <LockIcon />
                        <AlertTitle>{texts.denied}</AlertTitle>
                        <AlertDescription>
                            <p>{texts.deniedHint}</p>
                            {LOGIN && (
                                <>
                                    <p>{texts.loginHint}</p>
                                    {/* The login page sends the browser back to the application's start, so it opens on top. */}
                                    <Button asChild variant="link" className="h-auto p-0 underline">
                                        <a href="/_devtools/login" target="_top">
                                            {texts.login}
                                        </a>
                                    </Button>
                                </>
                            )}
                        </AlertDescription>
                    </Alert>
                </main>
            ) : (
                <main className="flex min-h-0 flex-1">
                    <div
                        className={cn(
                            'flex min-h-0 w-full flex-col md:w-96 md:border-r',
                            reading && trace && 'max-md:hidden',
                        )}
                    >
                        {history.failure === 'failed' && (
                            <Alert variant="destructive" className="m-2 w-auto">
                                <CircleAlertIcon />
                                <AlertTitle>{texts.failed}</AlertTitle>
                                <AlertDescription>
                                    <Button variant="outline" size="sm" onClick={history.refresh}>
                                        {texts.retry}
                                    </Button>
                                </AlertDescription>
                            </Alert>
                        )}
                        {history.notCleared && (
                            <Alert variant="destructive" className="m-2 w-auto">
                                <CircleAlertIcon />
                                <AlertTitle>{texts.notCleared}</AlertTitle>
                                <AlertDescription>
                                    <Button variant="outline" size="sm" onClick={() => void history.clear()}>
                                        {texts.retry}
                                    </Button>
                                </AlertDescription>
                            </Alert>
                        )}
                        <HistoryList
                            history={history}
                            texts={texts}
                            lang={settings.lang}
                            selected={selected}
                            select={(id) => {
                                setChosen({ id, seen: launcher.trace?.seen ?? 0 });
                                setReading(true);
                            }}
                        />
                    </div>
                    <div
                        className={cn(
                            'flex min-h-0 flex-1 flex-col overflow-auto',
                            !(reading && trace) && 'max-md:hidden',
                        )}
                    >
                        {trace ? (
                            <TraceView
                                key={trace.id}
                                summary={trace}
                                view={view}
                                show={setView}
                                texts={texts}
                                lang={settings.lang}
                                back={() => setReading(false)}
                            />
                        ) : (
                            <Empty>
                                <EmptyHeader>
                                    <EmptyDescription>{texts.choose}</EmptyDescription>
                                </EmptyHeader>
                            </Empty>
                        )}
                    </div>
                </main>
            )}
        </div>
    );
}
