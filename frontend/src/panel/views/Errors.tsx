import { CircleAlertIcon, InfoIcon } from 'lucide-react';
import { workFailed } from '@/api';
import { Alert, AlertDescription } from '@/components/ui/alert';
import type { Texts } from '@/texts';
import type { Trace } from '@/trace';
import { FieldList, FieldValue } from './FieldList';
import { named, SpanLine, SpanLink } from './SpanLink';
import { elapsed } from './Timeline';

const MASKED = '[masked]';

interface Props {
    trace: Trace;
    texts: Texts;
    lang: string;
    reveal: (index: number) => void;
}

/** What failed: the work itself, its spans, and the lines written at `error`. */
export function Errors({ trace, texts, lang, reveal }: Props) {
    const spans = trace.spans.filter((span) => span.failed);
    const lines = trace.logs.filter((log) => log.level === 'error');
    const masked = lines.some(
        (log) => log.message.includes(MASKED) || Object.values(log.fields).some((value) => value === MASKED),
    );

    const failed = workFailed(trace);

    if (!failed && spans.length === 0 && lines.length === 0) {
        return <p className="p-3 text-xs text-muted-foreground">{texts.nothingFailed}</p>;
    }

    return (
        <div className="flex flex-col gap-4 p-3">
            {failed && (
                <Alert variant="destructive">
                    <CircleAlertIcon />
                    <AlertDescription>
                        {trace.status === null ? texts.workFailed : texts.workFailedStatus(trace.status)}
                    </AlertDescription>
                </Alert>
            )}
            {spans.length > 0 && (
                <section aria-labelledby="errors-spans" className="flex flex-col gap-1">
                    <h3 id="errors-spans" className="text-xs font-semibold">
                        {texts.failedSpans}
                    </h3>
                    <ul>
                        {spans.map((span) => (
                            <SpanLine key={span.index} span={span} texts={texts} lang={lang} reveal={reveal} />
                        ))}
                    </ul>
                </section>
            )}
            {lines.length > 0 && (
                <section aria-labelledby="errors-lines" className="flex flex-col gap-2">
                    <h3 id="errors-lines" className="text-xs font-semibold">
                        {texts.errorLines}
                    </h3>
                    {masked && (
                        <Alert>
                            <InfoIcon />
                            <AlertDescription>{texts.maskedHint}</AlertDescription>
                        </Alert>
                    )}
                    <ul className="flex flex-col gap-2">
                        {lines.map((log, index) => {
                            const span = log.span === null ? null : trace.spans[log.span];
                            return (
                                <li key={index} className="flex min-w-0 flex-col gap-1 border-b pb-2">
                                    <div className="flex min-w-0 flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
                                        <span className="tabular-nums">{elapsed(log.at_us, lang)}</span>
                                        <span className="min-w-0 truncate font-mono">{log.target}</span>
                                        {span && (
                                            <span className="ml-auto flex min-w-0 items-center gap-1">
                                                {texts.inSpan}
                                                <span className="truncate font-mono">{named(span, texts)}</span>
                                                <SpanLink span={span} texts={texts} reveal={reveal} />
                                            </span>
                                        )}
                                    </div>
                                    <FieldValue value={log.message} texts={texts} />
                                    {Object.keys(log.fields).length > 0 && (
                                        <FieldList fields={log.fields} texts={texts} />
                                    )}
                                </li>
                            );
                        })}
                    </ul>
                </section>
            )}
        </div>
    );
}
