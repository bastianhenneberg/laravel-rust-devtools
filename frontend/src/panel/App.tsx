import { MonitorIcon, MoonIcon, SunIcon } from 'lucide-react';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { useSettings, type Theme } from './settings';
import { TEXTS, type Lang } from './texts';

const THEMES = [
    { value: 'system', icon: MonitorIcon },
    { value: 'light', icon: SunIcon },
    { value: 'dark', icon: MoonIcon },
] as const;

export function App() {
    const [settings, change] = useSettings();
    const texts = TEXTS[settings.lang];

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
                </div>
            </header>
            <main className="flex flex-1 overflow-auto">
                <Empty>
                    <EmptyHeader>
                        <EmptyTitle>{texts.nothingYet}</EmptyTitle>
                        <EmptyDescription>{texts.nothingYetHint}</EmptyDescription>
                    </EmptyHeader>
                </Empty>
            </main>
        </div>
    );
}
