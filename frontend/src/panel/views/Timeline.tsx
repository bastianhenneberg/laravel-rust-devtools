import { memo } from 'react';
import { uncovered } from '@/analysis';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import type { Level, Span, Trace } from '@/trace';
import { SPAN_TONES } from './kinds';

/** The width of the timeline in SVG units; a bar narrower than `THINNEST` would vanish. */
const WIDE = 1000;
const THINNEST = 2;
/** Indents by depth, written out so Tailwind finds them; deeper spans keep the deepest. */
const INDENTS = ['ps-0', 'ps-3', 'ps-6', 'ps-9', 'ps-12', 'ps-15', 'ps-18', 'ps-21', 'ps-24'];
const MARKS: Record<Level, string> = {
    debug: 'stroke-muted-foreground',
    info: 'stroke-foreground',
    warn: 'stroke-warning',
    error: 'stroke-destructive',
};
const TITLE = 200;

/** Microseconds in `lang`: as elapsed, or as microseconds below a tenth of one, which would read 0. */
export function elapsed(us: number, lang: string): string {
    if (us > 0 && us < 100) {
        return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 0 }).format(us)} µs`;
    }
    return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 1 }).format(us / 1000)} ms`;
}

const position = (us: number, end: number) => Math.min(WIDE, (us / end) * WIDE);

interface RowProps {
    span: Span;
    end: number;
    selected: boolean;
    texts: Texts;
    lang: string;
    select: (index: number) => void;
}

/** One span: its name, indented by its depth, and its bar. */
const Row = memo(function Row({ span, end, selected, texts, lang, select }: RowProps) {
    const x = position(span.start_us, end);
    const width = Math.max(THINNEST, position(span.duration_us ?? 0, end));
    const name = span.name || texts.spanKind[span.kind];
    const duration = span.duration_us === null ? texts.openSpan : elapsed(span.duration_us, lang);
    const tone = span.failed ? 'fill-destructive text-destructive' : SPAN_TONES[span.kind];

    return (
        <li>
            <button
                type="button"
                id={`span-${span.index}`}
                aria-pressed={selected}
                aria-label={texts.spanLabel(
                    name,
                    span.failed ? `${texts.spanKind[span.kind]}, ${texts.failedSpan}` : texts.spanKind[span.kind],
                    elapsed(span.start_us, lang),
                    span.open && span.duration_us !== null ? `${duration}, ${texts.openSpan}` : duration,
                )}
                onClick={() => select(span.index)}
                className="grid h-7 w-full grid-cols-[minmax(0,40%)_minmax(0,1fr)] items-center gap-2 px-3 text-left hover:bg-muted focus-visible:outline-2 focus-visible:-outline-offset-2 aria-pressed:bg-accent md:grid-cols-[minmax(0,18rem)_minmax(0,1fr)]"
            >
                <span
                    className={cn(
                        'flex min-w-0 items-center gap-1.5',
                        INDENTS[Math.min(span.depth, INDENTS.length - 1)],
                    )}
                >
                    <svg viewBox="0 0 8 8" aria-hidden="true" className={cn('size-2 shrink-0', tone)}>
                        <rect width="8" height="8" rx="2" />
                    </svg>
                    <span className="truncate font-mono text-xs">{name}</span>
                    <span className="ml-auto shrink-0 text-xs text-muted-foreground tabular-nums">{duration}</span>
                </span>
                <svg viewBox={`0 0 ${WIDE} 10`} preserveAspectRatio="none" aria-hidden="true" className="h-3 w-full">
                    {span.open ? (
                        <rect
                            x={Math.min(x, WIDE - width)}
                            y="1"
                            width={width}
                            height="8"
                            className={cn('fill-transparent stroke-current', tone)}
                            strokeDasharray="4 3"
                            vectorEffect="non-scaling-stroke"
                        />
                    ) : (
                        <rect x={Math.min(x, WIDE - width)} y="1" width={width} height="8" className={tone} />
                    )}
                </svg>
            </button>
        </li>
    );
});

interface Props {
    trace: Trace;
    selected: number | null;
    texts: Texts;
    lang: string;
    select: (index: number) => void;
}

/** The trace's spans on one time axis, in the order they started, and its log lines as marks. */
export function Timeline({ trace, selected, texts, lang, select }: Props) {
    const end = trace.end_us;
    const ticks = [0, 0.25, 0.5, 0.75, 1].map((share) => elapsed(end * share, lang));
    const outside = uncovered(trace);

    if (trace.spans.length === 0 && trace.logs.length === 0) {
        return <p className="p-3 text-xs text-muted-foreground">{texts.nothingRan}</p>;
    }

    return (
        <div className="flex flex-col py-2">
            {outside !== null && (
                <p className="px-3 pb-2 text-xs text-muted-foreground">
                    {texts.uncovered(elapsed(outside, lang), elapsed(trace.duration_us, lang))}
                </p>
            )}
            <div
                aria-hidden="true"
                className="grid grid-cols-[minmax(0,40%)_minmax(0,1fr)] gap-2 px-3 pb-1 md:grid-cols-[minmax(0,18rem)_minmax(0,1fr)]"
            >
                <span />
                <span className="@container flex justify-between text-[0.625rem] whitespace-nowrap text-muted-foreground tabular-nums">
                    {ticks.map((tick, index) => (
                        <span key={index} className={cn(index % 2 === 1 && 'hidden @3xs:inline')}>
                            {tick}
                        </span>
                    ))}
                </span>
            </div>
            {trace.logs.length > 0 && (
                <div className="grid h-7 grid-cols-[minmax(0,40%)_minmax(0,1fr)] items-center gap-2 border-b px-3 md:grid-cols-[minmax(0,18rem)_minmax(0,1fr)]">
                    <span className="truncate text-xs text-muted-foreground">
                        {texts.logs}: {trace.logs.length}
                    </span>
                    <svg
                        viewBox={`0 0 ${WIDE} 10`}
                        preserveAspectRatio="none"
                        aria-hidden="true"
                        className="h-3 w-full"
                    >
                        {trace.logs.map((log, index) => {
                            const at = Math.min(WIDE - 1, position(log.at_us, end));
                            return (
                                <line
                                    key={index}
                                    x1={at}
                                    x2={at}
                                    y1="0"
                                    y2="10"
                                    className={MARKS[log.level]}
                                    strokeWidth="2"
                                    vectorEffect="non-scaling-stroke"
                                >
                                    <title>{`${texts.level[log.level]}: ${log.message.slice(0, TITLE)}`}</title>
                                </line>
                            );
                        })}
                    </svg>
                </div>
            )}
            <ol aria-label={texts.timeline}>
                {trace.spans.map((span) => (
                    <Row
                        key={span.index}
                        span={span}
                        end={end}
                        selected={selected === span.index}
                        texts={texts}
                        lang={lang}
                        select={select}
                    />
                ))}
            </ol>
        </div>
    );
}
