import { useEffect, useState } from 'react';
import type { Lang } from './texts';

export type Theme = 'system' | 'light' | 'dark';

/** What the panel keeps in the browser between openings. */
export interface Settings {
    lang: Lang;
    theme: Theme;
}

const STORAGE = 'laravel-rust-devtools:panel';

/** The language the page asks for (`?lang=`), else the browser's: German for German, English otherwise. */
function defaultLang(): Lang {
    const asked = new URLSearchParams(location.search).get('lang') ?? navigator.language;

    return asked.toLowerCase().startsWith('de') ? 'de' : 'en';
}

export function load(): Settings {
    const settings: Settings = { lang: defaultLang(), theme: 'system' };
    try {
        const kept = JSON.parse(localStorage.getItem(STORAGE) ?? '{}') as Partial<Settings>;
        if (kept.lang === 'de' || kept.lang === 'en') {
            settings.lang = kept.lang;
        }
        if (kept.theme === 'light' || kept.theme === 'dark' || kept.theme === 'system') {
            settings.theme = kept.theme;
        }
    } catch {
        // Storage the browser denies keeps the defaults.
    }

    return settings;
}

function save(settings: Settings): void {
    try {
        localStorage.setItem(STORAGE, JSON.stringify(settings));
    } catch {
        // Without storage the settings last as long as the panel.
    }
}

/** The settings, kept in the browser, and their effect on the document: its language and theme. */
export function useSettings(): [Settings, (change: Partial<Settings>) => void] {
    const [settings, setSettings] = useState(load);

    useEffect(() => {
        document.documentElement.lang = settings.lang;
        const dark = matchMedia('(prefers-color-scheme: dark)');
        const apply = () =>
            document.documentElement.classList.toggle(
                'dark',
                settings.theme === 'dark' || (settings.theme === 'system' && dark.matches),
            );
        apply();
        dark.addEventListener('change', apply);

        return () => dark.removeEventListener('change', apply);
    }, [settings]);

    const change = (next: Partial<Settings>) =>
        setSettings((current) => {
            const changed = { ...current, ...next };
            save(changed);
            return changed;
        });

    return [settings, change];
}
