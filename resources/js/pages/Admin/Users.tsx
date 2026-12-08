import { router } from '@inertiajs/react';
import { useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface ProfileItem {
    id: number;
    telegram_id: number;
    display_name: string;
    username: string;
    is_premium: boolean;
    is_banned: boolean;
    ban_status: string;
    ban_reason: string;
    bot_blocked: boolean;
    order_count: number;
    submission_count: number;
    joined: string;
}

function xsrfToken(): string {
    const match = document.cookie.match(/XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : '';
}

const ACTIONS: Array<[string, string]> = [
    ['ban', 'Ban permanently'],
    ['unban', 'Unban'],
    ['suspend_1h', 'Suspend 1h'],
    ['suspend_6h', 'Suspend 6h'],
    ['suspend_24h', 'Suspend 24h'],
    ['suspend_7d', 'Suspend 7 days'],
];

export default function AdminUsers({ profiles }: { profiles: ProfileItem[] }) {
    const [selected, setSelected] = useState<number[]>([]);
    const [busy, setBusy] = useState(false);

    const toggle = (id: number) =>
        setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));

    const act = async (action: string) => {
        if (selected.length === 0) return;
        setBusy(true);
        await fetch('/admin/users/action/', {
            method: 'POST',
            credentials: 'same-origin',
            headers: {
                'Content-Type': 'application/json',
                'X-XSRF-TOKEN': xsrfToken(),
                'X-Requested-With': 'XMLHttpRequest',
            },
            body: JSON.stringify({ action, profile_ids: selected }),
        });
        setSelected([]);
        router.reload();
        setBusy(false);
    };

    return (
        <Layout>
            <div className="mx-auto max-w-[900px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Admin · <span style={{ color: 'var(--accent)' }}>Users</span>
                </h1>
                <AdminNav current="/admin/users/" />

                {selected.length > 0 && (
                    <div
                        className="mb-4 flex flex-wrap items-center gap-2 rounded-[10px] px-4 py-2.5 text-sm"
                        style={{ background: 'var(--accent-dim)', border: '1px solid rgba(0,230,138,0.3)' }}
                    >
                        <span className="mr-1">{selected.length} selected</span>
                        {ACTIONS.map(([action, label]) => (
                            <button
                                key={action}
                                type="button"
                                disabled={busy}
                                onClick={() => act(action)}
                                className="rounded-lg px-3 py-1 font-semibold"
                                style={{
                                    background: action === 'ban' ? 'rgba(239,68,68,0.15)' : 'rgba(255,255,255,0.06)',
                                    color: action === 'ban' ? '#f87171' : 'var(--fg)',
                                }}
                            >
                                {label}
                            </button>
                        ))}
                    </div>
                )}

                <div className="flex flex-col gap-2.5">
                    {profiles.map((p) => (
                        <div
                            key={p.id}
                            className="flex flex-wrap items-center gap-x-3.5 gap-y-1 rounded-2xl px-4 py-3 text-sm"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                        >
                            <input type="checkbox" checked={selected.includes(p.id)} onChange={() => toggle(p.id)} />
                            <span className="font-display font-bold">{p.display_name}</span>
                            {p.is_premium && (
                                <span
                                    className="rounded-full px-2 py-0.5 text-xs font-bold"
                                    style={{ background: 'rgba(59,130,246,0.15)', color: '#60a5fa' }}
                                >
                                    Premium
                                </span>
                            )}
                            <span
                                className="rounded-full px-2 py-0.5 text-xs font-bold"
                                style={{
                                    background: p.is_banned ? 'rgba(239,68,68,0.12)' : 'var(--accent-dim)',
                                    color: p.is_banned ? '#f87171' : 'var(--accent)',
                                }}
                            >
                                {p.ban_status}
                            </span>
                            {p.bot_blocked && (
                                <span
                                    className="rounded-full px-2 py-0.5 text-xs font-bold"
                                    style={{ background: 'rgba(251,191,36,0.15)', color: '#fbbf24' }}
                                >
                                    Bot blocked
                                </span>
                            )}
                            <span className="ml-auto text-xs" style={{ color: 'var(--muted)' }}>
                                ID {p.telegram_id} · Orders {p.order_count} · Submissions {p.submission_count} · Joined{' '}
                                {p.joined}
                                {p.ban_reason && <> · {p.ban_reason}</>}
                            </span>
                        </div>
                    ))}
                    {profiles.length === 0 && (
                        <p className="py-6 text-center text-sm" style={{ color: 'var(--muted)' }}>
                            No profiles yet.
                        </p>
                    )}
                </div>
            </div>
        </Layout>
    );
}
