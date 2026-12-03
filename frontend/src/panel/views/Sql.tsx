import type { Texts } from '@/texts';
import { FieldValue } from './FieldList';

const KEYWORDS = new Set(
    (
        'select from where and or not in is null as on join left right inner outer full cross using group by order ' +
        'having limit offset insert into values update set delete returning with distinct union all exists between ' +
        'like ilike case when then else end asc desc begin commit rollback savepoint release count sum min max avg ' +
        'for share nowait skip locked conflict do nothing create table alter drop index primary key references'
    ).split(' '),
);
const TOKENS =
    /('(?:[^']|'')*'?|"(?:[^"]|"")*"?|\$\d+|\?|\b\d+(?:\.\d+)?\b|[A-Za-z_][A-Za-z0-9_]*|\s+|[^\sA-Za-z0-9_'"?$]+|.)/g;

/** The class a token is shown with; every token is a text node, whatever it says. */
function tone(token: string): string | undefined {
    if (KEYWORDS.has(token.toLowerCase())) {
        return 'font-semibold text-chart-1';
    }
    if (token === '?' || /^\$\d+$/.test(token)) {
        return 'text-chart-5';
    }
    if (token.startsWith("'") || /^\d/.test(token)) {
        return 'text-chart-3';
    }
    return undefined;
}

/** A query's SQL with its keywords, placeholders and literals told apart. */
export function Sql({ sql, texts }: { sql: string; texts: Texts }) {
    return (
        <FieldValue value={sql} texts={texts}>
            {(shown) =>
                shown.match(TOKENS)?.map((token, index) => {
                    const className = tone(token);
                    return className ? (
                        <span key={index} className={className}>
                            {token}
                        </span>
                    ) : (
                        token
                    );
                })
            }
        </FieldValue>
    );
}
