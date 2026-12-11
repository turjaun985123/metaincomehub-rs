import { Head, Link, router } from '@inertiajs/react';
import { useState } from 'react';

import AdminLayout from '../../components/AdminLayout';

type SenderToken = string;

export interface AdminOrder {
    id: number;
    order_id: string;
    coin_name: string;
    username: string;
    sender_token: SenderToken;
    amount_k: string;
    total_amount: string;
    status: string;
    created_at: string;
    has_screenshot: boolean;
    group_send_error: string;
    group_send_state: string;
    group_send_started_at: string;
}

export interface OrderCounts {
    all: number;
    pending: number;
    approved: number;
    cancelled: number;
}

interface Props {
    orders: AdminOrder[];
    total: number;
    counts: OrderCounts;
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

/** Click-to-copy chip, mirroring the original admin template's copyText(). */
export function CopyChip({
    text,
    display,
    className,
    style,
}: {
    text: string;
    display: string;
    className: string;
    style?: React.CSSProperties;
}) {
    const [copied, setCopied] = useState(false);
    const copy = async () => {
        try {
            await navigator.clipboard.writeText(text);
        } catch {
            const el = document.createElement('textarea');
            el.value = text;
            document.body.appendChild(el);
            el.select();
            document.execCommand('copy');
            document.body.removeChild(el);
        }
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
    };
    return (
        <span className={`${className}${copied ? ' copied' : ''}`} style={style} onClick={copy}>
            {copied ? '✓ Copied' : display}
        </span>
    );
}

const STATUS_LABEL: Record<string, string> = {
    pending: 'Pending',
    approved: 'Approved',
    cancelled: 'Cancelled',
};

const EMPTY_COPY: Record<string, { icon: string; text: string }> = {
    '': { icon: 'fas fa-envelope-open', text: 'No orders found.' },
    pending: { icon: 'fas fa-envelope-open', text: 'No pending orders.' },
    approved: { icon: 'fas fa-check-circle', text: 'No approved orders.' },
    cancelled: { icon: 'fas fa-circle-xmark', text: 'No rejected orders.' },
};

/** Admin order cards with quick actions + bulk approve/cancel.
 * Card markup/classes are the original admin template's
 * (coins/templates/admin/coins/order/change_list.html + _order_card.html). */
export default function AdminOrders({ orders, total, counts, page, pages, status_filter, q }: Props) {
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

    const clearSearch = () => {
        setSearch('');
        const params = new URLSearchParams();
        if (status_filter) params.set('status', status_filter);
        const qs = params.toString();
        router.get(qs ? `/admin/orders/?${qs}` : '/admin/orders/');
    };

    const segments: { status: string; label: string; count: number }[] = [
        { status: '', label: 'All', count: counts.all },
        { status: 'pending', label: 'Pending', count: counts.pending },
        { status: 'approved', label: 'Approved', count: counts.approved },
        { status: 'cancelled', label: 'Rejected', count: counts.cancelled },
    ];

    const empty = EMPTY_COPY[status_filter] ?? EMPTY_COPY[''];

    return (
        <AdminLayout current="/admin/orders/">
            <Head title="Admin · Orders" />
            <div className="admin-orders mx-auto max-w-[860px] py-8">
                <h1 className="adm-title">
                    Admin · <span>Orders</span>
                </h1>

                <div className="orders-head">
                    <div className="orders-segments">
                        {segments.map((seg) => (
                            <button
                                key={seg.status || 'all'}
                                type="button"
                                onClick={() =>
                                    router.get(seg.status ? `/admin/orders/?status=${seg.status}` : '/admin/orders/')
                                }
                                className={`orders-segment${status_filter === seg.status ? ' is-active' : ''}`}
                            >
                                {seg.label}
                                <span className="orders-segment-count">{seg.count}</span>
                            </button>
                        ))}
                    </div>
                    <form
                        className="orders-search"
                        onSubmit={(e) => {
                            e.preventDefault();
                            goto(1);
                        }}
                    >
                        <span className="orders-search-field">
                            <i className="fas fa-search" />
                            <input
                                value={search}
                                onChange={(e) => setSearch(e.target.value)}
                                placeholder="Search order / user / token"
                            />
                            {search && (
                                <button
                                    type="button"
                                    className="orders-search-clear"
                                    aria-label="Clear search"
                                    onClick={clearSearch}
                                >
                                    <i className="fas fa-times" />
                                </button>
                            )}
                        </span>
                        <button type="submit" className="orders-search-btn">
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
                            className="adm-btn adm-btn-accent"
                            style={{ padding: '0.3rem 0.9rem' }}
                        >
                            Approve
                        </button>
                        <button
                            type="button"
                            disabled={busy}
                            onClick={() => bulk('cancel')}
                            className="adm-btn adm-btn-danger"
                            style={{ padding: '0.3rem 0.9rem' }}
                        >
                            Cancel
                        </button>
                    </div>
                )}

                {orders.length > 0 ? (
                    <div className="order-cards-grid">
                        {orders.map((order) => (
                            <div key={order.id} className={`order-card is-${order.status}`}>
                                <div className="order-card-header">
                                    <div style={{ display: 'flex', alignItems: 'center', gap: '0.6rem', minWidth: 0 }}>
                                        <input
                                            type="checkbox"
                                            checked={selected.includes(order.id)}
                                            onChange={() => toggle(order.id)}
                                        />
                                        <div className="order-id-wrap">
                                            <div className="order-id-label">Order</div>
                                            <div className="order-id-num">#{order.order_id}</div>
                                        </div>
                                    </div>
                                    <span className={`status-badge status-${order.status}`}>
                                        {STATUS_LABEL[order.status] ?? order.status}
                                    </span>
                                </div>

                                {order.has_screenshot ? (
                                    <div className="order-screenshot">
                                        <img
                                            src={`/coins/order/${order.order_id}/screenshot/`}
                                            alt="Payment screenshot"
                                            loading="lazy"
                                        />
                                    </div>
                                ) : (
                                    <div className="no-screenshot-placeholder">
                                        <i className="fas fa-file" /> No screenshot
                                    </div>
                                )}

                                {order.group_send_state === 'sending' && (
                                    <div className="adm-note" style={{ margin: '0.75rem 1rem 0' }}>
                                        <i className="fas fa-paper-plane" /> Sending screenshot to Telegram group
                                        {order.group_send_started_at ? ` since ${order.group_send_started_at}` : ''}
                                        …
                                    </div>
                                )}
                                {order.group_send_state === 'failed' && (
                                    <div className="adm-error" style={{ margin: '0.75rem 1rem 0' }}>
                                        <i className="fas fa-triangle-exclamation" /> Telegram group send failed
                                        {order.group_send_error ? `: ${order.group_send_error}` : ''}
                                    </div>
                                )}

                                <div className="order-card-body">
                                    <div className="order-row">
                                        <span className="order-row-label">Telegram</span>
                                        <span className="order-row-val">
                                            <a
                                                className="tg-link"
                                                href={`https://t.me/${order.username.replace(/^@/, '')}`}
                                                target="_blank"
                                                rel="noopener noreferrer"
                                            >
                                                {order.username}
                                            </a>
                                        </span>
                                    </div>
                                    {order.sender_token && (
                                        <div className="order-row">
                                            <span className="order-row-label">Sender / Token</span>
                                            <span className="order-row-val">
                                                <CopyChip
                                                    text={order.sender_token}
                                                    display={order.sender_token}
                                                    className="number-chip"
                                                    style={{ background: '#ede9fe', color: '#6d28d9', fontWeight: 700 }}
                                                />
                                            </span>
                                        </div>
                                    )}
                                    <div className="order-row">
                                        <span className="order-row-label">Coin</span>
                                        <span className="order-row-val">{order.coin_name}</span>
                                    </div>
                                    <div className="order-row">
                                        <span className="order-row-label">Amount</span>
                                        <span className="order-row-val">{order.amount_k}</span>
                                    </div>
                                    <div className="order-row">
                                        <span className="order-row-label">Total</span>
                                        <span className="order-row-val">
                                            <CopyChip
                                                text={order.total_amount}
                                                display={`৳ ${order.total_amount}`}
                                                className="amount-chip"
                                            />
                                        </span>
                                    </div>
                                    <div className="order-row">
                                        <span className="order-row-label">Date</span>
                                        <span
                                            className="order-row-val"
                                            style={{ color: 'var(--muted)', fontSize: '12px' }}
                                        >
                                            {order.created_at}
                                        </span>
                                    </div>
                                </div>

                                <div className="card-actions">
                                    {order.status !== 'approved' && (
                                        <button
                                            type="button"
                                            disabled={busy}
                                            className="btn-approve"
                                            onClick={() => quick(order, 'approve')}
                                        >
                                            <i className="fas fa-check-circle" /> Approve
                                        </button>
                                    )}
                                    {order.status !== 'cancelled' && (
                                        <button
                                            type="button"
                                            disabled={busy}
                                            className="btn-cancel"
                                            onClick={() => quick(order, 'cancel')}
                                        >
                                            <i className="fas fa-circle-xmark" /> Cancel
                                        </button>
                                    )}
                                    <Link href={`/admin/orders/${order.order_id}/`} className="btn-view">
                                        <i className="fas fa-eye" /> View
                                    </Link>
                                </div>
                            </div>
                        ))}
                    </div>
                ) : (
                    <div className="empty-state">
                        <div className="empty-icon">
                            <i className={empty.icon} />
                        </div>
                        <p>{empty.text}</p>
                    </div>
                )}

                <div className="mt-5 flex items-center justify-between text-sm" style={{ color: 'var(--muted)' }}>
                    <span>
                        {total} orders · page {page} of {Math.max(pages, 1)}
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
            </div>
        </AdminLayout>
    );
}
