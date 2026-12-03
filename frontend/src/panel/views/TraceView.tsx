import { ArrowLeftIcon } from 'lucide-react';
import type { TraceSummary } from '@/api';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import type { Texts } from '@/texts';
import { TraceFacts } from './TraceFacts';

interface Props {
    trace: TraceSummary;
    texts: Texts;
    lang: string;
    back: () => void;
}

/** One trace: what the history says of it. */
export function TraceView({ trace, texts, lang, back }: Props) {
    const started = new Intl.DateTimeFormat(lang, { dateStyle: 'medium', timeStyle: 'medium' });

    return (
        <section aria-labelledby="trace-name" className="flex min-w-0 flex-1 flex-col">
            <header className="flex flex-col gap-1 border-b px-3 py-2">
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
                    <Badge variant="secondary">{texts.kind[trace.kind]}</Badge>
                    <h2 id="trace-name" className="truncate text-sm font-semibold">
                        {trace.name}
                    </h2>
                </div>
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <TraceFacts trace={trace} texts={texts} lang={lang} />
                    <span className="text-xs text-muted-foreground">
                        {texts.started}{' '}
                        <time dateTime={new Date(trace.started_at_ms).toISOString()}>
                            {started.format(trace.started_at_ms)}
                        </time>
                    </span>
                </div>
            </header>
        </section>
    );
}
