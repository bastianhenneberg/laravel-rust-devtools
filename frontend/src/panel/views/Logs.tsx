import { useState } from 'react';
import { Input } from '@/components/ui/input';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import type { Texts } from '@/texts';
import type { Trace } from '@/trace';
import { LEVELS } from '@/wire';
import { LogLine } from './LogLine';

interface Props {
    trace: Trace;
    texts: Texts;
    lang: string;
    reveal: (index: number) => void;
}

/** The trace's log lines, filtered by level and by what they say. */
export function Logs({ trace, texts, lang, reveal }: Props) {
    const [levels, setLevels] = useState<string[]>([...LEVELS]);
    const [search, setSearch] = useState('');

    if (trace.logs.length === 0) {
        return <p className="p-3 text-xs text-muted-foreground">{texts.noLogs}</p>;
    }

    const counts = Object.fromEntries(
        LEVELS.map((level) => [level, trace.logs.filter((log) => log.level === level).length]),
    );
    const needle = search.trim().toLowerCase();
    const shown = trace.logs
        .map((log, index) => ({ log, index }))
        .filter(
            ({ log }) =>
                levels.includes(log.level) &&
                (needle === '' ||
                    log.message.toLowerCase().includes(needle) ||
                    log.target.toLowerCase().includes(needle)),
        );

    return (
        <div className="flex flex-col">
            <div className="flex flex-wrap items-center gap-2 border-b p-3">
                <ToggleGroup
                    type="multiple"
                    variant="outline"
                    size="sm"
                    // A level without lines shows as off: there is nothing of it to show.
                    value={levels.filter((level) => counts[level] > 0)}
                    onValueChange={setLevels}
                    aria-label={texts.levels}
                >
                    {LEVELS.map((level) => (
                        <ToggleGroupItem
                            key={level}
                            value={level}
                            disabled={counts[level] === 0}
                            className="tabular-nums"
                        >
                            {texts.level[level]} {counts[level]}
                        </ToggleGroupItem>
                    ))}
                </ToggleGroup>
                <Input
                    type="search"
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                    placeholder={texts.searchLogs}
                    aria-label={texts.searchLogs}
                    className="h-8 min-w-40 flex-1"
                />
            </div>
            {shown.length === 0 ? (
                <p className="p-3 text-xs text-muted-foreground">{texts.noLogsMatch}</p>
            ) : (
                <ol aria-label={texts.logView}>
                    {shown.map(({ log, index }) => (
                        <LogLine
                            key={index}
                            log={log}
                            trace={trace}
                            texts={texts}
                            lang={lang}
                            reveal={reveal}
                            className="px-3"
                        />
                    ))}
                </ol>
            )}
        </div>
    );
}
