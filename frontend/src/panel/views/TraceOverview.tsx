import { InfoIcon, TriangleAlertIcon } from 'lucide-react';
import { uncovered } from '@/analysis';
import { Alert, AlertDescription } from '@/components/ui/alert';
import type { Texts } from '@/texts';
import { LEVELS, SPAN_KINDS, type Trace } from '@/trace';
import { cn } from '@/lib/utils';
import { FieldList } from './FieldList';
import { SPAN_TONES } from './kinds';
import { elapsed } from './Timeline';

/** What a trace holds, counted, and what it couldn't keep. */
export function TraceOverview({ trace, texts, lang }: { trace: Trace; texts: Texts; lang: string }) {
    const kinds = SPAN_KINDS.map((kind) => ({
        kind,
        count: trace.spans.filter((span) => span.kind === kind).length,
    })).filter(({ count }) => count > 0);
    const levels = LEVELS.map((level) => ({
        level,
        count: trace.logs.filter((log) => log.level === level).length,
    })).filter(({ count }) => count > 0);
    const open = trace.spans.filter((span) => span.open).length;
    const dropped = trace.dropped.spans + trace.dropped.logs;
    const outside = uncovered(trace);

    return (
        <div className="flex flex-col gap-4 p-3">
            {(dropped > 0 || open > 0 || trace.broken > 0 || outside !== null) && (
                <div className="flex flex-col gap-2">
                    {dropped > 0 && (
                        <Alert>
                            <InfoIcon />
                            <AlertDescription>
                                {texts.leftOut(trace.dropped.spans, trace.dropped.logs)}
                            </AlertDescription>
                        </Alert>
                    )}
                    {open > 0 && (
                        <Alert>
                            <InfoIcon />
                            <AlertDescription>{texts.stillOpen(open)}</AlertDescription>
                        </Alert>
                    )}
                    {outside !== null && (
                        <Alert>
                            <InfoIcon />
                            <AlertDescription>
                                {texts.uncovered(elapsed(outside, lang), elapsed(trace.duration_us, lang))}
                            </AlertDescription>
                        </Alert>
                    )}
                    {trace.broken > 0 && (
                        <Alert>
                            <TriangleAlertIcon />
                            <AlertDescription>{texts.broken(trace.broken)}</AlertDescription>
                        </Alert>
                    )}
                </div>
            )}
            <section aria-labelledby="overview-ran" className="flex flex-col gap-2">
                <h3 id="overview-ran" className="text-xs font-semibold">
                    {texts.ran}
                </h3>
                {kinds.length === 0 ? (
                    <p className="text-xs text-muted-foreground">{texts.nothingRan}</p>
                ) : (
                    <ul className="flex flex-wrap gap-2">
                        {kinds.map(({ kind, count }) => (
                            <li key={kind} className="flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs">
                                <svg viewBox="0 0 8 8" aria-hidden="true" className={cn('size-2', SPAN_TONES[kind])}>
                                    <rect width="8" height="8" rx="2" />
                                </svg>
                                {texts.spanKinds(kind, count)}
                            </li>
                        ))}
                    </ul>
                )}
            </section>
            <section aria-labelledby="overview-written" className="flex flex-col gap-2">
                <h3 id="overview-written" className="text-xs font-semibold">
                    {texts.written}
                </h3>
                {levels.length === 0 ? (
                    <p className="text-xs text-muted-foreground">{texts.nothingWritten}</p>
                ) : (
                    <ul className="flex flex-wrap gap-2">
                        {levels.map(({ level, count }) => (
                            <li
                                key={level}
                                className={cn(
                                    'rounded-md border px-2 py-1 text-xs tabular-nums',
                                    level === 'error' && 'text-destructive',
                                    level === 'warn' && 'text-warning',
                                )}
                            >
                                {texts.level[level]}: {count}
                            </li>
                        ))}
                    </ul>
                )}
            </section>
            <section aria-labelledby="overview-fields" className="flex flex-col gap-2">
                <h3 id="overview-fields" className="text-xs font-semibold">
                    {texts.workFields}
                </h3>
                <FieldList fields={trace.fields} texts={texts} />
            </section>
        </div>
    );
}
