import { Head, Link, router, usePage } from '@inertiajs/react';
import { useRef, useState } from 'react';

import AdminLayout from '../../components/AdminLayout';

interface RecentOrder {
    order_id: string;
    coin_name: string;
    username: string;
    amount_k: string;
    total_amount: string;
    status: string;
    created_at: string;
}

interface Props {
    stats: Record<string, number>;
    recent_orders: RecentOrder[];
    recovery_telegram_id: string;
}

const STAT_CARDS: Array<[string, string, string, string]> = [
    // [stat key, label, href, icon]
    ['users', 'Users', '/admin/users/', 'fa-solid fa-users'],
    ['profiles', 'Telegram Profiles', '/admin/users/', 'fa-brands fa-telegram'],
    ['coins', 'Coins', '/admin/coins/', 'fa-solid fa-coins'],
    ['orders_pending', 'Pending Orders', '/admin/orders/?status=pending', 'fa-solid fa-hourglass-half'],
    ['orders_approved', 'Approved Orders', '/admin/orders/?status=approved', 'fa-solid fa-circle-check'],
    ['submissions', 'Submissions', '/admin/submissions/', 'fa-solid fa-file-arrow-up'],
    ['broadcasts_sent', 'Broadcast Messages Sent', '/admin/broadcast/', 'fa-solid fa-tower-broadcast'],
    ['banned', 'Banned Profiles', '/admin/users/', 'fa-solid fa-ban'],
];

const STATUS_STYLE: Record<string, { background: string; color: string }> = {
    pending: { background: 'rgba(251,191,36,0.15)', color: '#fbbf24' },
    approved: { background: 'var(--accent-dim)', color: 'var(--accent)' },
    cancelled: { background: 'rgba(239,68,68,0.12)', color: '#f87171' },
};

export default function AdminDashboard({ stats, recent_orders, recovery_telegram_id }: Props) {
    const page = usePage();
    const flash = page.flash as { status?: string; error?: string } | undefined;
    const [telegramId, setTelegramId] = useState(recovery_telegram_id);
    const [copied, setCopied] = useState(false);
    const linkRef = useRef<HTMLInputElement>(null);
    const recoveryUrl =
        typeof window !== 'undefined'
            ? `${window.location.origin}/admin/forgottenpassword`
            : '/admin/forgottenpassword';

    const saveRecoveryId = () => {
        router.post('/admin/security/recovery-telegram/', { telegram_id: telegramId });
    };

    const copyLink = async () => {
        try {
            await navigator.clipboard.writeText(recoveryUrl);
        } catch {
            linkRef.current?.select();
            document.execCommand('copy');
        }
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    };

    return (
        <AdminLayout current="/admin/">
            <Head title="Admin · Dashboard" />
            <div className="mx-auto max-w-[1100px] px-4 py-8 sm:px-6">
                <h1 className="adm-title">
                    Admin · <span>Dashboard</span>
                </h1>

                {flash?.status && <div className="adm-success">{flash.status}</div>}
                {flash?.error && <div className="adm-error">{flash.error}</div>}

                {/* Stat cards — 2-up on mobile, widening with the desktop shell */}
                <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-4">
                    {STAT_CARDS.map(([key, label, href, icon]) => (
                        <Link
                            key={key}
                            href={href}
                            className="adm-card"
                            style={{ color: 'inherit', textDecoration: 'none' }}
                        >
                            <div className="flex items-start justify-between gap-2">
                                <div
                                    className="font-display text-3xl font-extrabold"
                                    style={{ color: 'var(--accent)' }}
                                >
                                    {stats[key] ?? 0}
                                </div>
                                <i className={icon} style={{ color: 'var(--muted)', marginTop: '0.35rem' }} />
                            </div>
                            <div className="adm-muted" style={{ marginTop: '0.25rem' }}>
                                {label}
                            </div>
                        </Link>
                    ))}
                </div>

                {/* Quick links to pending work */}
                <h2 className="mt-8 mb-3 font-display text-base font-bold">Needs attention</h2>
                <div className="grid gap-4 sm:grid-cols-3">
                    <Link
                        href="/admin/orders/?status=pending"
                        className="adm-card flex items-center gap-3"
                        style={{ color: 'inherit', textDecoration: 'none' }}
                    >
                        <i className="fa-solid fa-hourglass-half" style={{ color: '#fbbf24', fontSize: '1.25rem' }} />
                        <span>
                            <span className="block font-display font-bold">
                                {stats.orders_pending ?? 0} pending orders
                            </span>
                            <span className="adm-muted">Review and approve or cancel</span>
                        </span>
                        <i
                            className="fa-solid fa-chevron-right ml-auto"
                            style={{ color: 'var(--muted)', fontSize: '0.75rem' }}
                        />
                    </Link>
                    <Link
                        href="/admin/submissions/"
                        className="adm-card flex items-center gap-3"
                        style={{ color: 'inherit', textDecoration: 'none' }}
                    >
                        <i
                            className="fa-solid fa-file-arrow-up"
                            style={{ color: 'var(--accent)', fontSize: '1.25rem' }}
                        />
                        <span>
                            <span className="block font-display font-bold">{stats.submissions ?? 0} submissions</span>
                            <span className="adm-muted">Instagram work waiting in sessions</span>
                        </span>
                        <i
                            className="fa-solid fa-chevron-right ml-auto"
                            style={{ color: 'var(--muted)', fontSize: '0.75rem' }}
                        />
                    </Link>
                    <Link
                        href="/admin/broadcast/"
                        className="adm-card flex items-center gap-3"
                        style={{ color: 'inherit', textDecoration: 'none' }}
                    >
                        <i
                            className="fa-solid fa-tower-broadcast"
                            style={{ color: 'var(--accent)', fontSize: '1.25rem' }}
                        />
                        <span>
                            <span className="block font-display font-bold">New broadcast</span>
                            <span className="adm-muted">{stats.broadcasts ?? 0} sent so far</span>
                        </span>
                        <i
                            className="fa-solid fa-chevron-right ml-auto"
                            style={{ color: 'var(--muted)', fontSize: '0.75rem' }}
                        />
                    </Link>
                </div>

                {/* Security — password recovery (user design 2026-12-09):
                    the recovery Telegram ID + the unlinked recovery URL
                    are saved ahead of time, before a password is ever
                    forgotten. */}
                <h2 className="mt-8 mb-3 font-display text-base font-bold">Security — password recovery</h2>
                <div className="adm-card">
                    <p className="adm-muted" style={{ marginBottom: '1rem' }}>
                        <strong style={{ color: 'var(--text)' }}>Before you ever forget your password:</strong> save
                        your Telegram ID here and copy the recovery link somewhere safe. If you get locked out, open
                        the recovery link — the bot will send a one-time reset code to this Telegram ID.
                    </p>
                    <label className="adm-label" htmlFor="recovery-telegram-id">
                        Recovery Telegram ID
                    </label>
                    <div className="flex flex-wrap items-center gap-2">
                        <input
                            id="recovery-telegram-id"
                            className="adm-input"
                            type="text"
                            inputMode="numeric"
                            placeholder="e.g. 123456789"
                            value={telegramId}
                            onChange={(event) => setTelegramId(event.target.value)}
                            style={{ maxWidth: '16rem' }}
                        />
                        <button type="button" className="adm-btn adm-btn-accent" onClick={saveRecoveryId}>
                            Save
                        </button>
                    </div>
                    <label className="adm-label" htmlFor="recovery-link" style={{ marginTop: '1rem' }}>
                        Recovery link (keep a copy)
                    </label>
                    <div className="flex flex-wrap items-center gap-2">
                        <input
                            id="recovery-link"
                            ref={linkRef}
                            className="adm-input"
                            type="text"
                            readOnly
                            value={recoveryUrl}
                            onFocus={(event) => event.target.select()}
                            style={{ maxWidth: '26rem' }}
                        />
                        <button type="button" className="adm-btn" onClick={copyLink}>
                            {copied ? 'Copied ✓' : 'Copy link'}
                        </button>
                    </div>
                </div>

                {/* Recent activity */}
                <h2 className="mt-8 mb-3 font-display text-base font-bold">Recent orders</h2>
                <div className="flex flex-col gap-2.5">
                    {recent_orders.map((order) => (
                        <Link
                            key={order.order_id}
                            href={`/admin/orders/${order.order_id}/`}
                            className="adm-card flex flex-wrap items-center gap-x-3.5 gap-y-1"
                            style={{
                                padding: '0.8rem 1rem',
                                fontSize: '0.88rem',
                                color: 'inherit',
                                textDecoration: 'none',
                            }}
                        >
                            <span className="font-display font-bold">{order.order_id}</span>
                            <span>
                                {order.coin_name} · {order.amount_k} · ৳{order.total_amount}
                            </span>
                            <span
                                className="rounded-full px-2 py-0.5 text-xs font-bold"
                                style={STATUS_STYLE[order.status] ?? STATUS_STYLE.pending}
                            >
                                {order.status}
                            </span>
                            <span className="ml-auto text-xs" style={{ color: 'var(--muted)' }}>
                                {order.username} · {order.created_at}
                            </span>
                        </Link>
                    ))}
                    {recent_orders.length === 0 && (
                        <div className="adm-card" style={{ padding: '1.5rem 1rem', textAlign: 'center' }}>
                            <p className="adm-muted">No orders yet — new coin orders will appear here.</p>
                        </div>
                    )}
                </div>
            </div>
        </AdminLayout>
    );
}
