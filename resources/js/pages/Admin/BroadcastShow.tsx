import { router, usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface BroadcastItem {
    id: number;
    text: string;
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

    useEffect(() => {
        if (!active) return;
        const timer = setInterval(() => router.reload(), 3000);
        return () => clearInterval(timer);
    }, [active]);

    return (
        <Layout>
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="mb-1 font-display text-2xl font-extrabold">
                    Broadcast <span style={{ color: 'var(--accent)' }}>#{broadcast.id}</span>
                </h1>
                <AdminNav current="/admin/broadcast/" />
                <p className="mb-6 text-sm" style={{ color: 'var(--muted)' }}>
                    By {broadcast.sender} · {broadcast.created_at} · Status: {broadcast.status}
                    {active && ' · auto-refreshing'}
                </p>

                {flash?.error && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(239,68,68,0.1)',
                            border: '1px solid rgba(239,68,68,0.3)',
                            color: '#fca5a5',
                        }}
                    >
                        {flash.error}
                    </div>
                )}
                {flash?.status && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(0,230,138,0.08)',
                            border: '1px solid rgba(0,230,138,0.3)',
                            color: 'var(--accent)',
                        }}
                    >
                        {flash.status}
                    </div>
                )}

                <div
                    className="mb-6 rounded-2xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <div className="mb-1 text-xs font-semibold tracking-wide" style={{ color: 'var(--muted)' }}>
                        MESSAGE PREVIEW
                    </div>
                    <div className="mb-5 text-sm" style={{ whiteSpace: 'pre-wrap' }}>
                        {broadcast.text}
                    </div>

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
                            className="mt-5 rounded-[10px] px-5 py-2.5 font-display text-sm font-bold"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            <i className="fas fa-paper-plane mr-2" />
                            Confirm &amp; send to {broadcast.total_count} users
                        </button>
                    )}
                </div>

                <h2 className="mb-3 font-display text-lg font-bold">Delivery report</h2>
                <div
                    className="overflow-hidden rounded-2xl"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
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
        </Layout>
    );
}
