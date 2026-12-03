import { ChartGanttIcon } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import type { Span } from '@/trace';
import { SPAN_TONES } from './kinds';
import { elapsed } from './Timeline';

/** A span's name, or its kind's when it has none. */
export const named = (span: Span, texts: Texts) => span.name || texts.spanKind[span.kind];

/** A button that opens `span` in the timeline. */
export function SpanLink({ span, texts, reveal }: { span: Span; texts: Texts; reveal: (index: number) => void }) {
    const label = texts.showInTimeline(named(span, texts));

    return (
        <Button
            variant="ghost"
            size="icon-sm"
            className="shrink-0"
            onClick={() => reveal(span.index)}
            aria-label={label}
            title={label}
        >
            <ChartGanttIcon />
        </Button>
    );
}

interface LineProps {
    span: Span;
    texts: Texts;
    lang: string;
    reveal: (index: number) => void;
}

/** The fields that say what a span of its kind worked on, the first one it has. */
const DETAILS = ['url.full', 'cache.key', 'db.query.text', 'messaging.destination.name'];

/** One span in a list: its kind, name, what it worked on, duration, how it failed, and the way into the timeline. */
export function SpanLine({ span, texts, lang, reveal }: LineProps) {
    const type = span.fields['error.type'];
    const status = span.fields['http.response.status_code'];
    const detail = DETAILS.map((name) => span.fields[name]).find((value) => typeof value === 'string');

    return (
        <li className="flex min-w-0 items-center gap-2 py-1 text-xs">
            <svg
                viewBox="0 0 8 8"
                aria-hidden="true"
                className={cn('size-2 shrink-0', span.failed ? 'fill-destructive' : SPAN_TONES[span.kind])}
            >
                <rect width="8" height="8" rx="2" />
            </svg>
            <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate font-mono" title={named(span, texts)}>
                    {named(span, texts)}
                    {typeof status === 'number' && <span className="text-muted-foreground"> {status}</span>}
                </span>
                {typeof detail === 'string' && (
                    <span className="truncate font-mono text-muted-foreground" title={detail}>
                        {detail}
                    </span>
                )}
            </span>
            {span.failed && (
                <Badge variant="destructive" title={texts.errorType}>
                    {typeof type === 'string' || typeof type === 'number' ? String(type) : texts.failedSpan}
                </Badge>
            )}
            <span className="shrink-0 text-muted-foreground tabular-nums">
                {span.duration_us === null ? texts.openSpan : elapsed(span.duration_us, lang)}
            </span>
            <SpanLink span={span} texts={texts} reveal={reveal} />
        </li>
    );
}
