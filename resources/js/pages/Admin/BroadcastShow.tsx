import { Head, router, usePage } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import AdminLayout from '../../components/AdminLayout';

interface BroadcastItem {
    id: number;
    text: string;
    text_html: string;
    photo_url: string | null;
    status: string;
    total_count: number;
    sent_count: number;
    failed_count: number;
    blocked_count: number;
    sender: string;
    created_at: string;
}

interface Delivery {
    id: number;
    chat_id: number;
    username: string;
    status: string;
    attempts: number;
    error: string;
}

interface Props {
    broadcast: BroadcastItem;
    deliveries: Delivery[];
}

const ACTIVE = ['queued', 'sending'];

/** Custom admin panel — broadcast progress + delivery report. */
export default function AdminBroadcastShow({ broadcast, deliveries }: Props) {
    const page = usePage();
    const flash = page.flash as { error?: string; status?: string } | undefined;
    const done = broadcast.sent_count + broadcast.failed_count + broadcast.blocked_count;
    const pct = broadcast.total_count > 0 ? Math.round((done / broadcast.total_count) * 100) : 0;
    const active = ACTIVE.includes(broadcast.status);

    // Realtime progress (2026-12-11): AdminLayout's SSE stream
    // re-emits `broadcast` events; a matching event reloads the page
    // props immediately (throttled to once a second). The old 3 s
    // polling remains only as a fallback for when no stream event
    // has arrived recently (stream down / tunnel quirk).
    const lastStreamEventAt = useRef(0);
    const lastReloadAt = useRef(0);
    useEffect(() => {
        if (!active) return;
        const onBroadcast = (event: Event) => {
            const detail = (event as CustomEvent<{ id?: number }>).detail;
            if (detail?.id !== broadcast.id) return;
            lastStreamEventAt.current = Date.now();
            if (Date.now() - lastReloadAt.current >= 1000) {
                lastReloadAt.current = Date.now();
                router.reload();
            }
        };
        window.addEventListener('mih:broadcast', onBroadcast);
        const timer = setInterval(() => {
            if (Date.now() - lastStreamEventAt.current > 10000) router.reload();
        }, 3000);
        return () => {
            window.removeEventListener('mih:broadcast', onBroadcast);
            clearInterval(timer);
        };
    }, [active, broadcast.id]);

    return (
        <AdminLayout current="/admin/broadcast/">
            <Head title="Admin · Broadcast" />
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="adm-title" style={{ marginBottom: '0.25rem' }}>
                    Broadcast <span>#{broadcast.id}</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.5rem' }}>
                    By {broadcast.sender} · {broadcast.created_at} · Status: {broadcast.status}
                    {active && ' · auto-refreshing'}
                </p>

                {flash?.error && <div className="adm-error">{flash.error}</div>}
                {flash?.status && <div className="adm-success">{flash.status}</div>}

                <div className="adm-card" style={{ marginBottom: '1.5rem' }}>
                    <div className="mb-1 text-xs font-semibold tracking-wide" style={{ color: 'var(--muted)' }}>
                        {broadcast.photo_url ? 'PHOTO + CAPTION PREVIEW' : 'MESSAGE PREVIEW'}
                    </div>
                    {broadcast.photo_url && (
                        <img
                            src={broadcast.photo_url}
                            alt="Broadcast photo"
                            style={{
                                marginBottom: '0.75rem',
                                maxWidth: '100%',
                                maxHeight: '320px',
                                borderRadius: '10px',
                                border: '1px solid rgba(255,255,255,0.1)',
                                objectFit: 'contain',
                            }}
                        />
                    )}
                    <div
                        className="tg-text mb-5 text-sm"
                        style={{ whiteSpace: 'pre-wrap' }}
                        dangerouslySetInnerHTML={{
                            __html: broadcast.text_html || (broadcast.photo_url ? '(no caption)' : ''),
                        }}
                    />

                    <div
                        className="mb-2 h-2.5 w-full overflow-hidden rounded-full"
                        style={{ background: 'rgba(255,255,255,0.08)' }}
                    >
                        <div
                            className="h-full rounded-full"
                            style={{ width: `${pct}%`, background: 'var(--accent)', transition: 'width 0.4s' }}
                        />
                    </div>
                    <div className="flex flex-wrap gap-x-5 gap-y-1 text-sm" style={{ color: 'var(--muted)' }}>
                        <span>
                            Queued: <b style={{ color: 'var(--fg)' }}>{broadcast.total_count - done}</b>
                        </span>
                        <span>
                            Sent: <b style={{ color: 'var(--accent)' }}>{broadcast.sent_count}</b>
                        </span>
                        <span>
                            Failed: <b style={{ color: '#f87171' }}>{broadcast.failed_count}</b>
                        </span>
                        <span>
                            Blocked: <b style={{ color: '#fbbf24' }}>{broadcast.blocked_count}</b>
                        </span>
                        <span>
                            Total: <b style={{ color: 'var(--fg)' }}>{broadcast.total_count}</b>
                        </span>
                    </div>

                    {broadcast.status === 'draft' && (
                        <button
                            type="button"
                            onClick={() => router.post(`/admin/broadcast/${broadcast.id}/send/`)}
                            className="adm-btn adm-btn-accent"
                            style={{ marginTop: '1.25rem' }}
                        >
                            <i className="fas fa-paper-plane mr-2" />
                            Confirm &amp; send to {broadcast.total_count} users
                        </button>
                    )}
                </div>

                <h2 className="mb-3 font-display text-lg font-bold">Delivery report</h2>
                <div className="adm-card" style={{ padding: 0, overflow: 'hidden' }}>
                    {deliveries.map((d) => (
                        <div
                            key={d.id}
                            className="flex items-center gap-3 px-4 py-2.5 text-sm"
                            style={{ borderBottom: '1px solid rgba(255,255,255,0.05)' }}
                        >
                            <span className="min-w-0 flex-1 truncate">
                                {d.username || `chat ${d.chat_id}`}
                                {d.error && (
                                    <span className="block truncate text-xs" style={{ color: '#f87171' }}>
                                        {d.error}
                                    </span>
                                )}
                            </span>
                            <span className="text-xs" style={{ color: 'var(--muted)' }}>
                                ×{d.attempts}
                            </span>
                            <span
                                className="rounded-full px-2.5 py-0.5 text-xs font-bold"
                                style={{
                                    background:
                                        d.status === 'sent'
                                            ? 'var(--accent-dim)'
                                            : d.status === 'blocked'
                                              ? 'rgba(251,191,36,0.15)'
                                              : d.status === 'failed'
                                                ? 'rgba(239,68,68,0.15)'
                                                : 'rgba(255,255,255,0.08)',
                                    color:
                                        d.status === 'sent'
                                            ? 'var(--accent)'
                                            : d.status === 'blocked'
                                              ? '#fbbf24'
                                              : d.status === 'failed'
                                                ? '#f87171'
                                                : 'var(--muted)',
                                }}
                            >
                                {d.status}
                            </span>
                        </div>
                    ))}
                    {deliveries.length === 0 && (
                        <p className="px-4 py-3 text-sm" style={{ color: 'var(--muted)' }}>
                            No deliveries.
                        </p>
                    )}
                </div>
            </div>
        </AdminLayout>
    );
}
