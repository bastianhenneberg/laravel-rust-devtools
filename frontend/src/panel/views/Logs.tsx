import { useState } from 'react';
import { Input } from '@/components/ui/input';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import { type Level, LEVELS, type Trace } from '@/trace';
import { FieldList, FieldValue } from './FieldList';
import { named, SpanLink } from './SpanLink';
import { elapsed } from './Timeline';

const TONES: Record<Level, string | undefined> = {
    debug: 'text-muted-foreground',
    info: undefined,
    warn: 'text-warning',
    error: 'text-destructive',
};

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
                    value={levels}
                    onValueChange={setLevels}
                    aria-label={texts.levels}
                >
                    {LEVELS.map((level) => {
                        const count = trace.logs.filter((log) => log.level === level).length;
                        return (
                            <ToggleGroupItem key={level} value={level} disabled={count === 0} className="tabular-nums">
                                {texts.level[level]} {count}
                            </ToggleGroupItem>
                        );
                    })}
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
                    {shown.map(({ log, index }) => {
                        const span = log.span === null ? null : trace.spans[log.span];
                        return (
                            <li key={index} className="flex min-w-0 flex-col gap-1 border-b px-3 py-2">
                                <div className="flex min-w-0 flex-wrap items-center gap-x-2 text-xs">
                                    <span className={cn('font-medium', TONES[log.level])}>
                                        {texts.level[log.level]}
                                    </span>
                                    <span className="text-muted-foreground tabular-nums">
                                        {elapsed(log.at_us, lang)}
                                    </span>
                                    <span className="min-w-0 truncate font-mono text-muted-foreground">
                                        {log.target}
                                    </span>
                                    {span && (
                                        <span className="ml-auto flex min-w-0 items-center gap-1 text-muted-foreground">
                                            {texts.inSpan}
                                            <span className="truncate font-mono">{named(span, texts)}</span>
                                            <SpanLink span={span} texts={texts} reveal={reveal} />
                                        </span>
                                    )}
                                </div>
                                <FieldValue value={log.message} texts={texts} />
                                {Object.keys(log.fields).length > 0 && <FieldList fields={log.fields} texts={texts} />}
                            </li>
                        );
                    })}
                </ol>
            )}
        </div>
    );
}
