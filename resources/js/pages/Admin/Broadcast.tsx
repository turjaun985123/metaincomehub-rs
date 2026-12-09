import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminLayout from '../../components/AdminLayout';

interface BroadcastItem {
    id: number;
    text: string;
    photo_url: string | null;
    status: string;
    total_count: number;
    sent_count: number;
    failed_count: number;
    blocked_count: number;
    sender: string;
    created_at: string;
}

interface Props {
    audience_count: number;
    history: BroadcastItem[];
}

const CAPTION_MAX = 1024;

/** Mirror of the server's telegram_format::to_html (same constructs,
 * same degrade-to-plain rules) so the compose preview shows what
 * Telegram will deliver. */
function formatPreviewHtml(input: string): string {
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

/** Custom admin panel — broadcast compose + history (live-only feature).
 *  Compose supports text broadcasts and photo broadcasts (workstream J):
 *  the photo is uploaded once to Telegram and delivered by file_id with
 *  the text as its caption (Telegram caption limit: 1024 characters). */
export default function AdminBroadcast({ audience_count, history }: Props) {
    const page = usePage();
    const flash = page.flash as { error?: string; status?: string } | undefined;
    const [text, setText] = useState('');
    const [mode, setMode] = useState<'text' | 'photo'>('text');
    const [photo, setPhoto] = useState<File | null>(null);
    const [photoPreview, setPhotoPreview] = useState<string | null>(null);

    const captionTooLong = mode === 'photo' && text.length > CAPTION_MAX;
    const canCompose = mode === 'text' ? !!text.trim() : !!photo && !captionTooLong;

    const pickPhoto = (file: File | null) => {
        setPhoto(file);
        setPhotoPreview((old) => {
            if (old) URL.revokeObjectURL(old);
            return file ? URL.createObjectURL(file) : null;
        });
    };

    const compose = () => {
        if (!canCompose) return;
        if (mode === 'photo' && photo) {
            router.post('/admin/broadcast/', { text, photo }, { forceFormData: true });
        } else {
            router.post('/admin/broadcast/', { text });
        }
    };

    return (
        <AdminLayout current="/admin/broadcast/">
            <Head title="Admin · Broadcast" />
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="adm-title" style={{ marginBottom: '0.25rem' }}>
                    Admin · <span>Broadcast</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.5rem' }}>
                    Send a message to every user who started the bot. Banned and blocked users are excluded. Sending is
                    queued and rate-limited to Telegram&apos;s limits, and resumes automatically if interrupted.
                </p>

                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <div className="adm-card" style={{ marginBottom: '2rem' }}>
                    <div className="mb-3 flex items-center justify-between">
                        <span className="font-display font-bold">New broadcast</span>
                        <span
                            className="rounded-full px-3 py-1 text-xs font-semibold"
                            style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                        >
                            Audience: {audience_count} users
                        </span>
                    </div>
                    <div className="admin-configs-nav" style={{ marginBottom: '1rem' }}>
                        <button
                            type="button"
                            onClick={() => setMode('text')}
                            className={`admin-configs-pill${mode === 'text' ? ' is-active' : ''}`}
                        >
                            <i className="fas fa-font" /> Text
                        </button>
                        <button
                            type="button"
                            onClick={() => setMode('photo')}
                            className={`admin-configs-pill${mode === 'photo' ? ' is-active' : ''}`}
                        >
                            <i className="fas fa-image" /> Photo
                        </button>
                    </div>

                    {mode === 'photo' && (
                        <div style={{ marginBottom: '0.75rem' }}>
                            <input
                                type="file"
                                accept="image/*"
                                onChange={(e) => pickPhoto(e.target.files?.[0] ?? null)}
                                className="adm-input"
                                style={{ padding: '0.55rem 0.8rem' }}
                            />
                            <p className="adm-muted mt-1 text-xs">
                                Max 10 MB. The photo is uploaded once to Telegram and then delivered to everyone by file
                                reference — fast, no per-user upload.
                            </p>
                            {photoPreview && (
                                <img
                                    src={photoPreview}
                                    alt="Broadcast photo preview"
                                    style={{
                                        marginTop: '0.75rem',
                                        maxWidth: '100%',
                                        maxHeight: '260px',
                                        borderRadius: '10px',
                                        border: '1px solid rgba(255,255,255,0.1)',
                                        objectFit: 'contain',
                                    }}
                                />
                            )}
                        </div>
                    )}

                    <textarea
                        value={text}
                        onChange={(e) => setText(e.target.value)}
                        rows={4}
                        placeholder={
                            mode === 'photo'
                                ? 'Write the caption that goes with the photo…'
                                : 'Write the message everyone will receive…'
                        }
                        className="adm-textarea"
                    />
                    <p className="adm-muted mt-1 text-xs">
                        Telegram styles: **bold**, _italic_, __underline__, ~~strike~~, ||spoiler||, `code`, and
                        [text](https://link) — the preview below shows how they will render.
                    </p>
                    {mode === 'photo' && (
                        <div
                            className="mt-1 text-right text-xs"
                            style={{ color: captionTooLong ? '#f87171' : 'var(--muted)' }}
                        >
                            {text.length}/{CAPTION_MAX} caption characters
                        </div>
                    )}
                    {text.trim() && (
                        <div
                            className="mt-3 rounded-[10px] px-4 py-3 text-sm"
                            style={{ background: 'rgba(0,230,138,0.05)', border: '1px dashed rgba(0,230,138,0.35)' }}
                        >
                            <div className="mb-1 text-xs font-semibold tracking-wide" style={{ color: 'var(--muted)' }}>
                                PREVIEW
                            </div>
                            <div
                                className="tg-text"
                                style={{ whiteSpace: 'pre-wrap' }}
                                dangerouslySetInnerHTML={{ __html: formatPreviewHtml(text) }}
                            />
                        </div>
                    )}
                    <button
                        type="button"
                        disabled={!canCompose}
                        onClick={compose}
                        className="adm-btn adm-btn-accent"
                        style={{ marginTop: '1rem' }}
                    >
                        Continue to confirm →
                    </button>
                </div>

                <h2 className="mb-3 font-display text-lg font-bold">History</h2>
                <div className="flex flex-col gap-3">
                    {history.map((item) => (
                        <Link
                            key={item.id}
                            href={`/admin/broadcast/${item.id}/`}
                            className="adm-card block"
                            style={{ color: 'inherit', textDecoration: 'none' }}
                        >
                            <div className="mb-1 flex items-center justify-between gap-3">
                                <span className="flex min-w-0 items-center gap-2 text-sm font-semibold">
                                    {item.photo_url && (
                                        <img
                                            src={item.photo_url}
                                            alt=""
                                            style={{
                                                width: '34px',
                                                height: '34px',
                                                borderRadius: '7px',
                                                objectFit: 'cover',
                                            }}
                                        />
                                    )}
                                    <span className="truncate">
                                        {item.text || (item.photo_url ? 'Photo broadcast' : '')}
                                    </span>
                                </span>
                                <span
                                    className="shrink-0 rounded-full px-2.5 py-0.5 text-xs font-bold"
                                    style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                                >
                                    {item.status}
                                </span>
                            </div>
                            <div className="text-xs" style={{ color: 'var(--muted)' }}>
                                By {item.sender} · {item.created_at} · Sent {item.sent_count}/{item.total_count}
                                {item.failed_count > 0 && <> · Failed {item.failed_count}</>}
                                {item.blocked_count > 0 && <> · Blocked {item.blocked_count}</>}
                            </div>
                        </Link>
                    ))}
                    {history.length === 0 && <p className="adm-muted">No broadcasts yet.</p>}
                </div>
            </div>
        </AdminLayout>
    );
}
