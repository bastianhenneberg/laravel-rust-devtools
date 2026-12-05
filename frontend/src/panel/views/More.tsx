import type { Texts } from '@/texts';
import type { Trace } from '@/trace';
import { type SpanKind, SPAN_KINDS } from '@/wire';
import { SpanLine } from './SpanLink';

const OTHERS: readonly SpanKind[] = SPAN_KINDS.filter((kind) => kind !== 'query');

interface Props {
    trace: Trace;
    texts: Texts;
    lang: string;
    reveal: (index: number) => void;
}

/** What else ran besides queries, by kind of span: outgoing HTTP, cache, Redis, mail, SMS, nested work. */
export function More({ trace, texts, lang, reveal }: Props) {
    const groups = OTHERS.map((kind) => ({ kind, spans: trace.spans.filter((span) => span.kind === kind) })).filter(
        ({ spans }) => spans.length > 0,
    );

    return (
        <div className="flex flex-col gap-4 p-3">
            {groups.length === 0 && <p className="text-xs text-muted-foreground">{texts.nothingMore}</p>}
            {groups.map(({ kind, spans }) => (
                <section key={kind} aria-labelledby={`more-${kind}`} className="flex flex-col gap-1">
                    <h3 id={`more-${kind}`} className="text-xs font-semibold">
                        {texts.spanKinds(kind, spans.length)}
                    </h3>
                    <ul>
                        {spans.map((span) => (
                            <SpanLine key={span.index} span={span} texts={texts} lang={lang} reveal={reveal} />
                        ))}
                    </ul>
                </section>
            ))}
            <p className="text-xs text-muted-foreground">{texts.eventsHint}</p>
        </div>
    );
}
