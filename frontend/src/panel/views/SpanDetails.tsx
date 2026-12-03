import { CircleAlertIcon, InfoIcon, XIcon } from 'lucide-react';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import type { Span, Trace } from '@/trace';
import { FieldList, FieldValue } from './FieldList';
import { milliseconds } from './Timeline';

interface Props {
    trace: Trace;
    span: Span;
    texts: Texts;
    lang: string;
    select: (index: number) => void;
    close: () => void;
}

/** One span: where it ran, how long, its fields and the lines written in it. */
export function SpanDetails({ trace, span, texts, lang, select, close }: Props) {
    const parent = span.parent === null ? null : trace.spans[span.parent];
    const lines = trace.logs.filter((log) => log.span === span.index);

    return (
        <section aria-labelledby="span-name" className="flex min-w-0 flex-col gap-3 p-3">
            <header className="flex items-start gap-2">
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <span className="text-xs text-muted-foreground">{texts.details}</span>
                    <h3 id="span-name" className="font-mono text-sm font-semibold break-all">
                        {span.name || texts.spanKind[span.kind]}
                    </h3>
                </div>
                <Button
                    variant="ghost"
                    size="icon-sm"
                    onClick={close}
                    aria-label={texts.closeDetails}
                    title={texts.closeDetails}
                >
                    <XIcon />
                </Button>
            </header>
            {span.failed && (
                <Alert variant="destructive">
                    <CircleAlertIcon />
                    <AlertDescription>{texts.failedSpan}</AlertDescription>
                </Alert>
            )}
            {span.open && (
                <Alert>
                    <InfoIcon />
                    <AlertDescription>{texts.openHint}</AlertDescription>
                </Alert>
            )}
            <dl className="grid grid-cols-[minmax(0,8rem)_minmax(0,1fr)] gap-x-3 gap-y-1 text-xs">
                <dt className="text-muted-foreground">{texts.kindLabel}</dt>
                <dd>{texts.spanKind[span.kind]}</dd>
                <dt className="text-muted-foreground">{texts.target}</dt>
                <dd className="font-mono break-all">{span.target}</dd>
                <dt className="text-muted-foreground">{texts.startedAfter}</dt>
                <dd className="tabular-nums">{milliseconds(span.start_us, lang)}</dd>
                <dt className="text-muted-foreground">{texts.duration}</dt>
                <dd className="tabular-nums">
                    {span.duration_us === null ? texts.openSpan : milliseconds(span.duration_us, lang)}
                </dd>
                <dt className="text-muted-foreground">{texts.parent}</dt>
                <dd className="min-w-0">
                    {parent ? (
                        <Button
                            variant="link"
                            className="h-auto max-w-full justify-start p-0 font-mono text-xs underline"
                            onClick={() => select(parent.index)}
                        >
                            <span className="truncate">{parent.name || texts.spanKind[parent.kind]}</span>
                        </Button>
                    ) : (
                        texts.workItself
                    )}
                </dd>
            </dl>
            <section aria-labelledby="span-fields" className="flex flex-col gap-2">
                <h4 id="span-fields" className="text-xs font-semibold">
                    {texts.fields}
                </h4>
                <FieldList fields={span.fields} texts={texts} />
            </section>
            {lines.length > 0 && (
                <section aria-labelledby="span-lines" className="flex flex-col gap-2">
                    <h4 id="span-lines" className="text-xs font-semibold">
                        {texts.linesHere}
                    </h4>
                    <ul className="flex flex-col gap-1">
                        {lines.map((log, index) => (
                            <li key={index} className="flex min-w-0 gap-2 text-xs">
                                <span
                                    className={cn(
                                        'shrink-0 font-medium',
                                        log.level === 'error' && 'text-destructive',
                                        log.level === 'warn' && 'text-warning',
                                    )}
                                >
                                    {texts.level[log.level]}
                                </span>
                                <span className="shrink-0 text-muted-foreground tabular-nums">
                                    {milliseconds(log.at_us, lang)}
                                </span>
                                <span className="min-w-0 flex-1">
                                    <FieldValue value={log.message} texts={texts} />
                                </span>
                            </li>
                        ))}
                    </ul>
                </section>
            )}
        </section>
    );
}
