import {
    ArrowLeftIcon,
    ChartGanttIcon,
    CircleAlertIcon,
    DatabaseIcon,
    LayersIcon,
    LayoutListIcon,
    ScrollTextIcon,
    TriangleAlertIcon,
    type LucideIcon,
} from 'lucide-react';
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { workFailed, type TraceSummary } from '@/api';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import { type Trace, useTrace } from '@/trace';
import { Errors } from './Errors';
import { Logs } from './Logs';
import { More } from './More';
import { Queries } from './Queries';
import { SpanDetails } from './SpanDetails';
import { Timeline } from './Timeline';
import { TraceActions } from './TraceActions';
import { TraceFacts } from './TraceFacts';
import { TraceOverview } from './TraceOverview';

export type View = 'overview' | 'timeline' | 'sql' | 'logs' | 'more' | 'errors';

/** Each view's tab: its symbol, its name, and how many things it shows, if it counts any. */
const TABS: { view: View; icon: LucideIcon; name: (texts: Texts) => string; count?: (trace: Trace) => number }[] = [
    { view: 'overview', icon: LayoutListIcon, name: (texts) => texts.overview },
    { view: 'timeline', icon: ChartGanttIcon, name: (texts) => texts.timeline, count: (trace) => trace.spans.length },
    {
        view: 'sql',
        icon: DatabaseIcon,
        name: (texts) => texts.sql,
        count: (trace) => trace.spans.filter((span) => span.kind === 'query').length,
    },
    { view: 'logs', icon: ScrollTextIcon, name: (texts) => texts.logView, count: (trace) => trace.logs.length },
    {
        view: 'more',
        icon: LayersIcon,
        name: (texts) => texts.more,
        count: (trace) => trace.spans.filter((span) => span.kind !== 'query').length,
    },
    {
        view: 'errors',
        icon: TriangleAlertIcon,
        name: (texts) => texts.errors,
        count: (trace) =>
            Number(workFailed(trace)) +
            trace.spans.filter((span) => span.failed).length +
            trace.logs.filter((log) => log.level === 'error').length,
    },
];

/** Whether the window is at least as wide as `query` asks; the tabs stand beside the view from there. */
function useMedia(query: string): boolean {
    return useSyncExternalStore(
        (changed) => {
            const media = window.matchMedia(query);
            media.addEventListener('change', changed);
            return () => media.removeEventListener('change', changed);
        },
        () => window.matchMedia(query).matches,
    );
}

interface Props {
    summary: TraceSummary;
    view: View;
    show: (view: View) => void;
    texts: Texts;
    lang: string;
    back: () => void;
}

/** One trace: what the history says of it, and what it holds, view by view. */
export function TraceView({ summary, view, show, texts, lang, back }: Props) {
    const started = new Intl.DateTimeFormat(lang, { dateStyle: 'medium', timeStyle: 'medium' });
    const [retry, setRetry] = useState(0);
    const loaded = useTrace(summary.id, retry);
    const [span, setSpan] = useState<number | null>(null);
    const wide = useMedia('(min-width: 768px)');
    const beside = useMedia('(min-width: 1280px)');
    // Closing a span gives the focus back to its row, which a narrow panel hid while it was open.
    const closed = useRef<number | null>(null);
    useEffect(() => {
        if (span === null && closed.current !== null) {
            document.getElementById(`span-${closed.current}`)?.focus();
            closed.current = null;
        }
    }, [span]);

    // Opening a span from another view shows it in the timeline, its row in sight.
    const revealed = useRef<number | null>(null);
    const reveal = useCallback(
        (index: number) => {
            revealed.current = index;
            setSpan(index);
            show('timeline');
        },
        [show],
    );
    useEffect(() => {
        if (view === 'timeline' && revealed.current !== null) {
            document.getElementById(`span-${revealed.current}`)?.scrollIntoView({ block: 'nearest' });
            revealed.current = null;
        }
    });

    const trace = loaded.state === 'ready' ? loaded.trace : null;
    const chosen = trace && span !== null ? (trace.spans[span] ?? null) : null;

    return (
        <section aria-labelledby="trace-name" className="flex min-w-0 flex-1 flex-col">
            <header className="flex flex-col gap-2 border-b px-3 py-2 md:flex-row md:items-center md:justify-between">
                <div className="flex min-w-0 flex-col gap-1">
                    <div className="flex min-w-0 items-center gap-2">
                        <Button
                            variant="ghost"
                            size="icon-sm"
                            className="md:hidden"
                            onClick={back}
                            aria-label={texts.back}
                            title={texts.back}
                        >
                            <ArrowLeftIcon />
                        </Button>
                        <Badge variant="secondary">{texts.kind[summary.kind]}</Badge>
                        <h2 id="trace-name" className="truncate text-sm font-semibold">
                            {summary.name}
                        </h2>
                    </div>
                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                        <TraceFacts trace={summary} texts={texts} lang={lang} />
                        <span className="text-xs text-muted-foreground">
                            {texts.started}{' '}
                            <time dateTime={new Date(summary.started_at_ms).toISOString()}>
                                {started.format(summary.started_at_ms)}
                            </time>
                        </span>
                    </div>
                </div>
                {loaded.state === 'ready' && (
                    <TraceActions trace={loaded.trace} body={loaded.body} texts={texts} lang={lang} />
                )}
            </header>
            {loaded.state === 'loading' && (
                <p role="status" className="p-3 text-xs text-muted-foreground">
                    {texts.loading}
                </p>
            )}
            {loaded.state === 'missing' && <p className="p-3 text-xs text-muted-foreground">{texts.missing}</p>}
            {loaded.state === 'failed' && (
                <Alert variant="destructive" className="m-3 w-auto">
                    <CircleAlertIcon />
                    <AlertTitle>{texts.loadFailed}</AlertTitle>
                    <AlertDescription>
                        <Button variant="outline" size="sm" onClick={() => setRetry((count) => count + 1)}>
                            {texts.retry}
                        </Button>
                    </AlertDescription>
                </Alert>
            )}
            {trace && (
                <Tabs
                    value={view}
                    onValueChange={(value) => show(value as View)}
                    orientation={wide ? 'vertical' : 'horizontal'}
                    className="min-h-0 flex-1 gap-0 md:flex-row"
                >
                    <div className="border-b md:w-40 md:shrink-0 md:border-r md:border-b-0">
                        <TabsList
                            variant="line"
                            aria-label={texts.views}
                            className="w-full justify-start overflow-x-auto rounded-none px-2 md:py-2"
                        >
                            {TABS.map(({ view: tab, icon: Icon, name, count }) => {
                                const counted = count?.(trace);
                                return (
                                    <TabsTrigger
                                        key={tab}
                                        value={tab}
                                        className={cn('flex-none', counted === 0 && 'opacity-60')}
                                    >
                                        <Icon aria-hidden="true" />
                                        {name(texts)}
                                        {counted !== undefined && (
                                            <span className="text-xs text-muted-foreground tabular-nums">
                                                {counted}
                                            </span>
                                        )}
                                    </TabsTrigger>
                                );
                            })}
                        </TabsList>
                    </div>
                    <TabsContent value="overview" className="min-w-0">
                        <TraceOverview trace={trace} texts={texts} lang={lang} />
                    </TabsContent>
                    <TabsContent value="sql" className="min-w-0">
                        <Queries trace={trace} texts={texts} lang={lang} reveal={reveal} />
                    </TabsContent>
                    <TabsContent value="logs" className="min-w-0">
                        <Logs trace={trace} texts={texts} lang={lang} reveal={reveal} />
                    </TabsContent>
                    <TabsContent value="more" className="min-w-0">
                        <More trace={trace} texts={texts} lang={lang} reveal={reveal} />
                    </TabsContent>
                    <TabsContent value="errors" className="min-w-0">
                        <Errors trace={trace} texts={texts} lang={lang} reveal={reveal} />
                    </TabsContent>
                    <TabsContent value="timeline" className="min-w-0">
                        <div className={cn(chosen && beside && 'grid grid-cols-[minmax(0,1fr)_24rem]')}>
                            <div className={cn('min-w-0', chosen && !beside && 'hidden')}>
                                <Timeline trace={trace} selected={span} texts={texts} lang={lang} select={setSpan} />
                            </div>
                            {chosen && (
                                <div className="min-w-0 border-l max-xl:border-l-0 xl:sticky xl:top-0 xl:self-start">
                                    <SpanDetails
                                        trace={trace}
                                        span={chosen}
                                        texts={texts}
                                        lang={lang}
                                        select={setSpan}
                                        close={() => {
                                            closed.current = chosen.index;
                                            setSpan(null);
                                        }}
                                    />
                                </div>
                            )}
                        </div>
                    </TabsContent>
                </Tabs>
            )}
        </section>
    );
}
