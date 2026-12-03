import { TriangleAlertIcon } from 'lucide-react';
import { useMemo, useState } from 'react';
import { type QueryRow, queries } from '@/analysis';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import type { Texts } from '@/texts';
import type { Trace } from '@/trace';
import { Sql } from './Sql';
import { named, SpanLink } from './SpanLink';
import { elapsed } from './Timeline';

type Order = 'order' | 'statement';

interface Props {
    trace: Trace;
    texts: Texts;
    lang: string;
    reveal: (index: number) => void;
}

/** One query as it ran: its SQL, how long, and what stands out about it. */
function Row({
    row,
    texts,
    lang,
    reveal,
}: {
    row: QueryRow;
    texts: Texts;
    lang: string;
    reveal: (index: number) => void;
}) {
    const { span } = row;
    const type = span.fields['error.type'];

    if (row.boundary) {
        return (
            <li
                className={cn(
                    'flex items-center gap-2 border-b px-3 py-1 text-xs text-muted-foreground',
                    row.boundary === 'rollback' && 'text-warning',
                )}
            >
                <span className="font-mono">{named(span, texts)}</span>
                <span className="flex-1">{texts.boundary[row.boundary]}</span>
                <span className="tabular-nums">
                    {span.duration_us === null ? texts.openSpan : elapsed(span.duration_us, lang)}
                </span>
                <SpanLink span={span} texts={texts} reveal={reveal} />
            </li>
        );
    }

    return (
        <li
            className={cn(
                'flex min-w-0 items-start gap-2 border-b px-3 py-2',
                row.depth > 0 && 'border-l-2 border-l-chart-1/40',
                span.failed && 'bg-destructive/5',
            )}
        >
            <div className="flex min-w-0 flex-1 flex-col gap-1">
                <Sql sql={row.statement ?? named(span, texts)} texts={texts} />
                <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
                    <span className="tabular-nums">
                        {span.duration_us === null ? texts.openSpan : elapsed(span.duration_us, lang)}
                    </span>
                    {row.slow && <Badge variant="warning">{texts.slow}</Badge>}
                    {row.runs > 1 && <Badge variant="warning">{texts.runs(row.runs)}</Badge>}
                    {row.depth > 0 && <span>{texts.inTransaction}</span>}
                    {span.failed && (
                        <Badge variant="destructive" title={texts.errorType}>
                            {typeof type === 'string' || typeof type === 'number' ? String(type) : texts.failedSpan}
                        </Badge>
                    )}
                </div>
            </div>
            <SpanLink span={span} texts={texts} reveal={reveal} />
        </li>
    );
}

/** The trace's queries: in the order they ran or by statement, with duplicates, N+1 and slow ones marked. */
export function Queries({ trace, texts, lang, reveal }: Props) {
    const [order, setOrder] = useState<Order>('order');
    const found = useMemo(() => queries(trace), [trace]);

    if (found.rows.length === 0) {
        return <p className="p-3 text-xs text-muted-foreground">{texts.noQueries}</p>;
    }

    return (
        <div className="flex flex-col">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b p-3">
                <p className="flex flex-wrap gap-x-3 text-xs text-muted-foreground tabular-nums">
                    <span>{texts.sqlSummary(found.rows.length, elapsed(found.total_us, lang))}</span>
                    {found.repeated > 0 && (
                        <span className="text-warning">{texts.repeatedStatements(found.repeated)}</span>
                    )}
                    {found.slow > 0 && <span className="text-warning">{texts.slowQueries(found.slow)}</span>}
                </p>
                <ToggleGroup
                    type="single"
                    variant="outline"
                    size="sm"
                    value={order}
                    onValueChange={(value) => value && setOrder(value as Order)}
                    aria-label={texts.queryOrder}
                    className="ml-auto"
                >
                    <ToggleGroupItem value="order">{texts.inOrder}</ToggleGroupItem>
                    <ToggleGroupItem value="statement">{texts.byStatement}</ToggleGroupItem>
                </ToggleGroup>
            </div>
            {found.hints.length > 0 && (
                <div className="flex flex-col gap-2 border-b p-3">
                    {found.hints.map((hint) => (
                        <Alert key={`${hint.parent?.index ?? ''}:${hint.statement}`} variant="warning">
                            <TriangleAlertIcon />
                            <AlertDescription className="flex flex-col gap-1">
                                <span>
                                    {texts.nPlusOne(hint.spans.length, hint.parent ? named(hint.parent, texts) : null)}
                                </span>
                                <Sql sql={hint.statement} texts={texts} />
                            </AlertDescription>
                        </Alert>
                    ))}
                </div>
            )}
            {order === 'order' ? (
                <ol aria-label={texts.inOrder}>
                    {found.rows.map((row) => (
                        <Row key={row.span.index} row={row} texts={texts} lang={lang} reveal={reveal} />
                    ))}
                </ol>
            ) : (
                <ol aria-label={texts.byStatement}>
                    {found.groups.map((group) => (
                        <li key={group.statement} className="flex min-w-0 items-start gap-2 border-b px-3 py-2">
                            <div className="flex min-w-0 flex-1 flex-col gap-1">
                                <Sql sql={group.statement} texts={texts} />
                                <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground tabular-nums">
                                    <span className={cn(group.spans.length > 1 && 'text-warning')}>
                                        {texts.runs(group.spans.length)}
                                    </span>
                                    <span>{texts.total(elapsed(group.total_us, lang))}</span>
                                </div>
                            </div>
                            {group.spans[0] && <SpanLink span={group.spans[0]} texts={texts} reveal={reveal} />}
                        </li>
                    ))}
                </ol>
            )}
        </div>
    );
}
