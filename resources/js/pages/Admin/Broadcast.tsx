import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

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

interface Props {
    audience_count: number;
    history: BroadcastItem[];
}

/** Custom admin panel — broadcast compose + history (live-only feature). */
export default function AdminBroadcast({ audience_count, history }: Props) {
    const page = usePage();
    const flash = page.flash as { error?: string; status?: string } | undefined;
    const [text, setText] = useState('');

    const compose = () => {
        if (!text.trim()) return;
        router.post('/admin/broadcast/', { text });
    };

    return (
        <Layout>
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="mb-1 font-display text-2xl font-extrabold">
                    Admin · <span style={{ color: 'var(--accent)' }}>Broadcast</span>
                </h1>
                <AdminNav current="/admin/broadcast/" />
                <p className="mb-6 text-sm" style={{ color: 'var(--muted)' }}>
                    Send a message to every user who started the bot. Banned and blocked users are excluded. Sending is
                    queued and rate-limited to Telegram&apos;s limits, and resumes automatically if interrupted.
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

                <div
                    className="mb-8 rounded-2xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <div className="mb-3 flex items-center justify-between">
                        <span className="font-display font-bold">New broadcast</span>
                        <span
                            className="rounded-full px-3 py-1 text-xs font-semibold"
                            style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                        >
                            Audience: {audience_count} users
                        </span>
                    </div>
                    <textarea
                        value={text}
                        onChange={(e) => setText(e.target.value)}
                        rows={4}
                        placeholder="Write the message everyone will receive…"
                        className="w-full rounded-[10px] px-4 py-3 text-sm outline-none"
                        style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                    />
                    {text.trim() && (
                        <div
                            className="mt-3 rounded-[10px] px-4 py-3 text-sm"
                            style={{ background: 'rgba(0,230,138,0.05)', border: '1px dashed rgba(0,230,138,0.35)' }}
                        >
                            <div className="mb-1 text-xs font-semibold tracking-wide" style={{ color: 'var(--muted)' }}>
                                PREVIEW
                            </div>
                            <div style={{ whiteSpace: 'pre-wrap' }}>{text}</div>
                        </div>
                    )}
                    <button
                        type="button"
                        disabled={!text.trim()}
                        onClick={compose}
                        className="mt-4 rounded-[10px] px-5 py-2.5 font-display text-sm font-bold"
                        style={{ background: 'var(--accent)', color: '#0a0e17', opacity: text.trim() ? 1 : 0.5 }}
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
                            className="block rounded-2xl p-4"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)', color: 'inherit' }}
                        >
                            <div className="mb-1 flex items-center justify-between gap-3">
                                <span className="truncate text-sm font-semibold">{item.text}</span>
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
                    {history.length === 0 && (
                        <p className="text-sm" style={{ color: 'var(--muted)' }}>
                            No broadcasts yet.
                        </p>
                    )}
                </div>
            </div>
        </Layout>
    );
}
