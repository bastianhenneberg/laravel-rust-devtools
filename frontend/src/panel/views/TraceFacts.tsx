import { CircleAlertIcon, DatabaseIcon, RepeatIcon, TriangleAlertIcon } from 'lucide-react';
import type { TraceSummary } from '@/api';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';

/** The colour of a status: success, redirect, client error, server error. */
function statusTone(status: number | null, failed: boolean): string {
    if (failed || (status ?? 0) >= 500) {
        return 'text-destructive';
    }
    if (status === null) {
        return 'text-muted-foreground';
    }
    return status >= 400 ? 'text-warning' : status >= 300 ? 'text-info' : 'text-success';
}

/** What a trace measured and what deserves a look, in one line. */
export function TraceFacts({ trace, texts, lang }: { trace: TraceSummary; texts: Texts; lang: string }) {
    const number = new Intl.NumberFormat(lang, { maximumFractionDigits: 1 });
    const failed = trace.failed || (trace.status ?? 0) >= 500;

    return (
        <span className="flex items-center gap-3 text-xs text-muted-foreground tabular-nums">
            {trace.status !== null ? (
                <span className={cn('font-semibold', statusTone(trace.status, trace.failed))}>
                    <span className="sr-only">{texts.status(trace.status)}</span>
                    <span aria-hidden="true">{trace.status}</span>
                </span>
            ) : failed ? (
                <span className="font-semibold text-destructive">{texts.failedWork}</span>
            ) : null}
            <span>{number.format(trace.duration_us / 1000)} ms</span>
            <span className="flex items-center gap-1" title={texts.queries(trace.queries)}>
                <DatabaseIcon aria-hidden="true" className="size-3" />
                <span className="sr-only">{texts.queries(trace.queries)}</span>
                <span aria-hidden="true">{trace.queries}</span>
            </span>
            {trace.repeated > 0 && (
                <span className="flex items-center gap-1 text-warning" title={texts.repeated(trace.repeated)}>
                    <RepeatIcon aria-hidden="true" className="size-3" />
                    <span className="sr-only">{texts.repeated(trace.repeated)}</span>
                    <span aria-hidden="true">{trace.repeated}</span>
                </span>
            )}
            {trace.warnings > 0 && (
                <span className="flex items-center gap-1 text-warning" title={texts.warnings(trace.warnings)}>
                    <TriangleAlertIcon aria-hidden="true" className="size-3" />
                    <span className="sr-only">{texts.warnings(trace.warnings)}</span>
                    <span aria-hidden="true">{trace.warnings}</span>
                </span>
            )}
            {trace.failed && trace.status !== null && trace.status < 500 && (
                <span className="flex items-center text-destructive" title={texts.failedWork}>
                    <CircleAlertIcon aria-hidden="true" className="size-3" />
                    <span className="sr-only">{texts.failedWork}</span>
                </span>
            )}
        </span>
    );
}
