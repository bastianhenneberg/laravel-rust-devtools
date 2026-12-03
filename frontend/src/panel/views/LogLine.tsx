import { elapsed, named } from '@/format';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import type { Log, Trace } from '@/trace';
import { FieldList, FieldValue } from './FieldList';
import { LEVEL_TONES } from './kinds';
import { SpanLink } from './SpanLink';

interface Props {
    log: Log;
    trace: Trace;
    texts: Texts;
    lang: string;
    reveal: (index: number) => void;
    className?: string;
}

/** One log line in a list: its level, when, where from, the span it was written in, and what it says. */
export function LogLine({ log, trace, texts, lang, reveal, className }: Props) {
    const span = log.span === null ? null : trace.spans[log.span];

    return (
        <li className={cn('flex min-w-0 flex-col gap-1 border-b py-2', className)}>
            <div className="flex min-w-0 flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
                <span className={cn('font-medium', LEVEL_TONES[log.level])}>{texts.level[log.level]}</span>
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
            {Object.keys(log.fields).length > 0 && <FieldList fields={log.fields} texts={texts} />}
        </li>
    );
}
