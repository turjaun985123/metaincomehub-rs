/** Mirror of the server's telegram_format::to_html (same constructs,
 * same degrade-to-plain rules) so admin previews show what Telegram
 * will deliver. Shared by the broadcast composer and the Bot &
 * Messages start-message editor. */
export function formatPreviewHtml(input: string): string {
    const escapeHtml = (s: string) =>
        s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
    let out = '';
    let i = 0;
    const delimited = (delim: string): [string, number] | null => {
        const start = i + delim.length;
        const close = input.indexOf(delim, start);
        if (close === -1) return null;
        const inner = input.slice(start, close);
        if (!inner || /^\s|\s$/.test(inner)) return null;
        return [inner, close + delim.length];
    };
    while (i < input.length) {
        let html: string | null = null;
        let next = i;
        if (input.startsWith('```', i)) {
            const m = delimited('```');
            if (m) {
                html = `<pre>${escapeHtml(m[0])}</pre>`;
                next = m[1];
            }
        } else if (input[i] === '`') {
            const m = delimited('`');
            if (m) {
                html = `<code>${escapeHtml(m[0])}</code>`;
                next = m[1];
            }
        } else if (input[i] === '[') {
            const close = input.indexOf('](', i + 1);
            const end = close === -1 ? -1 : input.indexOf(')', close + 2);
            if (close !== -1 && end > close + 2 && close > i + 1) {
                html = `<a href="${escapeHtml(input.slice(close + 2, end))}">${escapeHtml(input.slice(i + 1, close))}</a>`;
                next = end + 1;
            }
        } else if (input.startsWith('**', i)) {
            const m = delimited('**');
            if (m) {
                html = `<strong>${escapeHtml(m[0])}</strong>`;
                next = m[1];
            }
        } else if (input.startsWith('__', i)) {
            const m = delimited('__');
            if (m) {
                html = `<u>${escapeHtml(m[0])}</u>`;
                next = m[1];
            }
        } else if (input.startsWith('~~', i)) {
            const m = delimited('~~');
            if (m) {
                html = `<s>${escapeHtml(m[0])}</s>`;
                next = m[1];
            }
        } else if (input.startsWith('||', i)) {
            const m = delimited('||');
            if (m) {
                html = `<span class="tg-spoiler">${escapeHtml(m[0])}</span>`;
                next = m[1];
            }
        } else if (input[i] === '*') {
            const m = delimited('*');
            if (m) {
                html = `<strong>${escapeHtml(m[0])}</strong>`;
                next = m[1];
            }
        } else if (input[i] === '_') {
            const m = delimited('_');
            if (m) {
                html = `<em>${escapeHtml(m[0])}</em>`;
                next = m[1];
            }
        }
        if (html !== null) {
            out += html;
            i = next;
        } else {
            out += escapeHtml(input[i]);
            i += 1;
        }
    }
    return out;
}
