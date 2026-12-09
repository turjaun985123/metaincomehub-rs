import { Head, router } from '@inertiajs/react';
import { useState } from 'react';

import AdminLayout from '../../components/AdminLayout';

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

interface Props {
    profiles: ProfileItem[];
    total: number;
    page: number;
    pages: number;
    q: string;
}

export default function AdminUsers({ profiles, total, page, pages, q }: Props) {
    const [selected, setSelected] = useState<number[]>([]);
    const [busy, setBusy] = useState(false);
    const [search, setSearch] = useState(q);

    const goto = (next: number) => {
        const params = new URLSearchParams();
        if (search.trim()) params.set('q', search.trim());
        params.set('page', String(next));
        router.get(`/admin/users/?${params.toString()}`);
    };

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
        <AdminLayout current="/admin/users/">
            <Head title="Admin · Users" />
            <div className="mx-auto max-w-[900px] py-8">
                <h1 className="adm-title">
                    Admin · <span>Users</span>
                </h1>

                <form
                    style={{ display: 'flex', gap: '0.5rem', alignItems: 'center', marginBottom: '1rem' }}
                    onSubmit={(e) => {
                        e.preventDefault();
                        goto(1);
                    }}
                >
                    <input
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Search name, @username, Telegram ID or email"
                        className="adm-input"
                        style={{ flex: 1, minWidth: 0, padding: '0.55rem 0.85rem', fontSize: '0.9rem' }}
                    />
                    <button type="submit" className="adm-btn adm-btn-accent" style={{ padding: '0.55rem 1.1rem' }}>
                        <i className="fa-solid fa-magnifying-glass" /> Search
                    </button>
                    {q && (
                        <button
                            type="button"
                            className="adm-btn"
                            style={{ padding: '0.55rem 1rem' }}
                            onClick={() => {
                                setSearch('');
                                router.get('/admin/users/');
                            }}
                        >
                            Clear
                        </button>
                    )}
                </form>

                {q && (
                    <p className="adm-muted" style={{ marginBottom: '1rem' }}>
                        {total} {total === 1 ? 'user' : 'users'} found for ‘{q}’
                    </p>
                )}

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
                                className={`adm-btn ${action === 'ban' ? 'adm-btn-danger' : ''}`}
                                style={{ padding: '0.3rem 0.8rem', fontSize: '0.82rem' }}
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
                            className="adm-card flex flex-wrap items-center gap-x-3.5 gap-y-1"
                            style={{ padding: '0.8rem 1rem', fontSize: '0.88rem' }}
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
                        <p className="adm-muted" style={{ padding: '1.5rem 0', textAlign: 'center' }}>
                            {q ? <>No users found for ‘{q}’.</> : 'No profiles yet.'}
                        </p>
                    )}
                </div>

                {total > 0 && (
                    <div className="mt-5 flex items-center justify-between text-sm" style={{ color: 'var(--muted)' }}>
                        <span>
                            {total} users · page {page} of {Math.max(pages, 1)}
                        </span>
                        <span className="flex gap-2">
                            <button
                                type="button"
                                disabled={page <= 1}
                                onClick={() => goto(page - 1)}
                                className="adm-btn"
                                style={{ opacity: page <= 1 ? 0.4 : 1, padding: '0.4rem 0.9rem' }}
                            >
                                ← Prev
                            </button>
                            <button
                                type="button"
                                disabled={page >= pages}
                                onClick={() => goto(page + 1)}
                                className="adm-btn"
                                style={{ opacity: page >= pages ? 0.4 : 1, padding: '0.4rem 0.9rem' }}
                            >
                                Next →
                            </button>
                        </span>
                    </div>
                )}
            </div>
        </AdminLayout>
    );
}
