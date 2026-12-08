import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

export interface AdminOrder {
    id: number;
    order_id: string;
    coin_name: string;
    username: string;
    sender_token: string;
    amount_k: string;
    total_amount: string;
    status: string;
    created_at: string;
    has_screenshot: boolean;
}

interface Props {
    orders: AdminOrder[];
    total: number;
    page: number;
    pages: number;
    status_filter: string;
    q: string;
}

function xsrfToken(): string {
    const match = document.cookie.match(/XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : '';
}

async function postJson(path: string, body: unknown): Promise<Record<string, unknown>> {
    const res = await fetch(path, {
        method: 'POST',
        credentials: 'same-origin',
        headers: {
            'Content-Type': 'application/json',
            'X-XSRF-TOKEN': xsrfToken(),
            'X-Requested-With': 'XMLHttpRequest',
        },
        body: JSON.stringify(body),
    });
    return (await res.json().catch(() => ({}))) as Record<string, unknown>;
}

const STATUS_STYLE: Record<string, { bg: string; fg: string }> = {
    pending: { bg: 'rgba(245,158,11,0.15)', fg: '#f59e0b' },
    approved: { bg: 'rgba(0,230,138,0.12)', fg: '#00e68a' },
    cancelled: { bg: 'rgba(239,68,68,0.12)', fg: '#ef4444' },
};

/** Admin order cards with quick actions + bulk approve/cancel. */
export default function AdminOrders({ orders, total, page, pages, status_filter, q }: Props) {
    const [selected, setSelected] = useState<number[]>([]);
    const [search, setSearch] = useState(q);
    const [busy, setBusy] = useState(false);

    const toggle = (id: number) =>
        setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));

    const quick = async (order: AdminOrder, action: 'approve' | 'cancel') => {
        setBusy(true);
        await postJson(`/admin/coins/order/${order.order_id}/quick-action/`, { action });
        router.reload();
        setBusy(false);
    };

    const bulk = async (action: 'approve' | 'cancel') => {
        if (selected.length === 0) return;
        setBusy(true);
        await postJson('/admin/orders/bulk/', { action, order_ids: selected });
        setSelected([]);
        router.reload();
        setBusy(false);
    };

    const goto = (next: number) => {
        const params = new URLSearchParams();
        if (status_filter) params.set('status', status_filter);
        if (search) params.set('q', search);
        params.set('page', String(next));
        router.get(`/admin/orders/?${params.toString()}`);
    };

    return (
        <Layout>
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Admin · <span style={{ color: 'var(--accent)' }}>Orders</span>
                </h1>
                <AdminNav current="/admin/orders/" />

                <div className="mb-4 flex flex-wrap items-center gap-2">
                    {['', 'pending', 'approved', 'cancelled'].map((s) => (
                        <button
                            key={s || 'all'}
                            type="button"
                            onClick={() => router.get(s ? `/admin/orders/?status=${s}` : '/admin/orders/')}
                            className="rounded-full px-3.5 py-1.5 text-sm font-semibold capitalize"
                            style={{
                                background: status_filter === s ? 'var(--accent)' : 'rgba(255,255,255,0.05)',
                                color: status_filter === s ? '#0a0e17' : 'var(--fg)',
                                border: '1px solid var(--border)',
                            }}
                        >
                            {s || 'All'}
                        </button>
                    ))}
                    <form
                        className="ml-auto flex gap-2"
                        onSubmit={(e) => {
                            e.preventDefault();
                            goto(1);
                        }}
                    >
                        <input
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                            placeholder="Search order / user / token"
                            className="rounded-[10px] px-3 py-1.5 text-sm outline-none"
                            style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                        />
                        <button
                            type="submit"
                            className="rounded-[10px] px-3.5 py-1.5 text-sm font-semibold"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            Search
                        </button>
                    </form>
                </div>

                {selected.length > 0 && (
                    <div
                        className="mb-4 flex items-center gap-2 rounded-[10px] px-4 py-2.5 text-sm"
                        style={{ background: 'var(--accent-dim)', border: '1px solid rgba(0,230,138,0.3)' }}
                    >
                        <span className="flex-1">{selected.length} selected</span>
                        <button
                            type="button"
                            disabled={busy}
                            onClick={() => bulk('approve')}
                            className="rounded-lg px-3 py-1 font-semibold"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            Approve
                        </button>
                        <button
                            type="button"
                            disabled={busy}
                            onClick={() => bulk('cancel')}
                            className="rounded-lg px-3 py-1 font-semibold"
                            style={{ background: 'rgba(239,68,68,0.15)', color: '#f87171' }}
                        >
                            Cancel
                        </button>
                    </div>
                )}

                <div className="flex flex-col gap-3">
                    {orders.map((order) => {
                        const style = STATUS_STYLE[order.status] ?? STATUS_STYLE.pending;
                        return (
                            <div
                                key={order.id}
                                className="rounded-2xl p-4"
                                style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                            >
                                <div className="flex flex-wrap items-center gap-2.5">
                                    <input
                                        type="checkbox"
                                        checked={selected.includes(order.id)}
                                        onChange={() => toggle(order.id)}
                                    />
                                    <Link
                                        href={`/admin/orders/${order.order_id}/`}
                                        className="font-display font-bold"
                                        style={{ color: 'var(--accent)' }}
                                    >
                                        #{order.order_id}
                                    </Link>
                                    <span
                                        className="rounded-full px-2.5 py-0.5 text-xs font-bold capitalize"
                                        style={{ background: style.bg, color: style.fg }}
                                    >
                                        {order.status}
                                    </span>
                                    <span className="ml-auto text-xs" style={{ color: 'var(--muted)' }}>
                                        {order.created_at}
                                    </span>
                                </div>
                                <div
                                    className="mt-2 grid gap-1 text-sm sm:grid-cols-2"
                                    style={{ color: 'var(--muted)' }}
                                >
                                    <span>
                                        User: <b style={{ color: 'var(--fg)' }}>{order.username}</b>
                                    </span>
                                    <span>
                                        Coin: <b style={{ color: 'var(--fg)' }}>{order.coin_name}</b>
                                    </span>
                                    <span>
                                        Amount: <b style={{ color: 'var(--fg)' }}>{order.amount_k}</b> · Total:{' '}
                                        <b style={{ color: 'var(--fg)' }}>৳{order.total_amount}</b>
                                    </span>
                                    <span>
                                        Token:{' '}
                                        {order.sender_token ? (
                                            <code
                                                className="rounded-md px-2 py-0.5 text-xs"
                                                style={{ background: 'rgba(139,92,246,0.15)', color: '#a78bfa' }}
                                            >
                                                {order.sender_token}
                                            </code>
                                        ) : (
                                            '—'
                                        )}
                                    </span>
                                </div>
                                {order.status === 'pending' && (
                                    <div className="mt-3 flex gap-2">
                                        <button
                                            type="button"
                                            disabled={busy}
                                            onClick={() => quick(order, 'approve')}
                                            className="rounded-lg px-3.5 py-1.5 text-sm font-semibold"
                                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                                        >
                                            <i className="fas fa-check mr-1.5" /> Approve
                                        </button>
                                        <button
                                            type="button"
                                            disabled={busy}
                                            onClick={() => quick(order, 'cancel')}
                                            className="rounded-lg px-3.5 py-1.5 text-sm font-semibold"
                                            style={{ background: 'rgba(239,68,68,0.12)', color: '#f87171' }}
                                        >
                                            <i className="fas fa-xmark mr-1.5" /> Cancel
                                        </button>
                                    </div>
                                )}
                            </div>
                        );
                    })}
                    {orders.length === 0 && (
                        <p className="py-6 text-center text-sm" style={{ color: 'var(--muted)' }}>
                            No orders found.
                        </p>
                    )}
                </div>

                <div className="mt-5 flex items-center justify-between text-sm" style={{ color: 'var(--muted)' }}>
                    <span>
                        {total} orders · page {page} of {Math.max(pages, 1)}
                    </span>
                    <span className="flex gap-2">
                        <button
                            type="button"
                            disabled={page <= 1}
                            onClick={() => goto(page - 1)}
                            className="rounded-lg px-3 py-1.5 font-semibold"
                            style={{
                                background: 'rgba(255,255,255,0.05)',
                                border: '1px solid var(--border)',
                                color: 'var(--fg)',
                                opacity: page <= 1 ? 0.4 : 1,
                            }}
                        >
                            ← Prev
                        </button>
                        <button
                            type="button"
                            disabled={page >= pages}
                            onClick={() => goto(page + 1)}
                            className="rounded-lg px-3 py-1.5 font-semibold"
                            style={{
                                background: 'rgba(255,255,255,0.05)',
                                border: '1px solid var(--border)',
                                color: 'var(--fg)',
                                opacity: page >= pages ? 0.4 : 1,
                            }}
                        >
                            Next →
                        </button>
                    </span>
                </div>
            </div>
        </Layout>
    );
}
