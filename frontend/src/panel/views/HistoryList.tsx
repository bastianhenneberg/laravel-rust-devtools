import { FilterIcon, RefreshCwIcon, Trash2Icon } from 'lucide-react';
import { useMemo, useState } from 'react';
import { hinted } from '@/api';
import { KINDS, type TraceKind } from '@/wire';
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Toggle } from '@/components/ui/toggle';
import type { History } from '@/history';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import { KIND_ICONS } from './kinds';
import { TraceFacts } from './TraceFacts';

interface Props {
    history: History;
    texts: Texts;
    lang: string;
    selected: string | null;
    select: (id: string) => void;
}

/** The history: every trace the application recorded, the newest first, to filter and choose from. */
export function HistoryList({ history, texts, lang, selected, select }: Props) {
    const [kind, setKind] = useState<TraceKind | 'all'>('all');
    const [search, setSearch] = useState('');
    const [hintsOnly, setHintsOnly] = useState(false);
    const time = new Intl.DateTimeFormat(lang, { hour: '2-digit', minute: '2-digit', second: '2-digit' });

    const shown = useMemo(() => {
        const needle = search.trim().toLowerCase();
        return history.traces.filter(
            (trace) =>
                (kind === 'all' || trace.kind === kind) &&
                (!hintsOnly || hinted(trace)) &&
                (needle === '' || trace.name.toLowerCase().includes(needle)),
        );
    }, [history.traces, kind, search, hintsOnly]);

    return (
        <section aria-label={texts.history} className="flex min-h-0 flex-1 flex-col">
            <div className="flex flex-col gap-2 border-b p-2">
                <Input
                    type="search"
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                    placeholder={texts.search}
                    aria-label={texts.search}
                    className="h-8"
                />
                <div className="flex items-center gap-1">
                    <NativeSelect
                        size="sm"
                        value={kind}
                        onChange={(event) => setKind(event.target.value as TraceKind | 'all')}
                        aria-label={texts.kindLabel}
                    >
                        {(['all', ...KINDS] as const).map((value) => (
                            <NativeSelectOption key={value} value={value}>
                                {texts.kinds[value]}
                            </NativeSelectOption>
                        ))}
                    </NativeSelect>
                    <Toggle
                        className="ml-auto"
                        size="sm"
                        variant="outline"
                        pressed={hintsOnly}
                        onPressedChange={setHintsOnly}
                        aria-label={texts.hintsOnly}
                        title={texts.hintsOnly}
                    >
                        <FilterIcon />
                    </Toggle>
                    <Button
                        variant="ghost"
                        size="icon-sm"
                        onClick={history.refresh}
                        aria-label={texts.refresh}
                        title={texts.refresh}
                    >
                        <RefreshCwIcon />
                    </Button>
                    <AlertDialog>
                        <AlertDialogTrigger asChild>
                            <Button
                                variant="ghost"
                                size="icon-sm"
                                aria-label={texts.clear}
                                title={texts.clear}
                                disabled={history.traces.length === 0}
                            >
                                <Trash2Icon />
                            </Button>
                        </AlertDialogTrigger>
                        <AlertDialogContent size="sm">
                            <AlertDialogHeader>
                                <AlertDialogTitle>{texts.clearTitle}</AlertDialogTitle>
                                <AlertDialogDescription>{texts.clearText}</AlertDialogDescription>
                            </AlertDialogHeader>
                            <AlertDialogFooter>
                                <AlertDialogCancel>{texts.cancel}</AlertDialogCancel>
                                <AlertDialogAction variant="destructive" onClick={() => void history.clear()}>
                                    {texts.clearConfirm}
                                </AlertDialogAction>
                            </AlertDialogFooter>
                        </AlertDialogContent>
                    </AlertDialog>
                </div>
            </div>
            {history.traces.length === 0 && !history.loading ? (
                <Empty>
                    <EmptyHeader>
                        <EmptyTitle>{texts.nothingYet}</EmptyTitle>
                        <EmptyDescription>{texts.nothingYetHint}</EmptyDescription>
                    </EmptyHeader>
                </Empty>
            ) : shown.length === 0 && !history.loading ? (
                <p className="p-4 text-sm text-muted-foreground">{texts.noMatch}</p>
            ) : (
                <ul className="min-h-0 flex-1 overflow-y-auto" aria-label={texts.history}>
                    {shown.map((trace) => {
                        const Icon = KIND_ICONS[trace.kind];
                        const current = trace.id === selected;
                        return (
                            <li key={trace.id}>
                                <button
                                    type="button"
                                    onClick={() => select(trace.id)}
                                    aria-current={current ? 'true' : undefined}
                                    className={cn(
                                        'flex w-full flex-col gap-1 border-b px-3 py-2 text-left outline-none hover:bg-accent focus-visible:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset',
                                        current && 'bg-accent',
                                    )}
                                >
                                    <span className="flex min-w-0 items-center gap-2 text-sm">
                                        <Icon aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />
                                        <span className="sr-only">{texts.kind[trace.kind]}:</span>
                                        <span className="truncate font-medium">{trace.name}</span>
                                        <time
                                            className="ml-auto shrink-0 text-xs text-muted-foreground tabular-nums"
                                            dateTime={new Date(trace.started_at_ms).toISOString()}
                                        >
                                            {time.format(trace.started_at_ms)}
                                        </time>
                                    </span>
                                    <TraceFacts trace={trace} texts={texts} lang={lang} />
                                </button>
                            </li>
                        );
                    })}
                </ul>
            )}
        </section>
    );
}
