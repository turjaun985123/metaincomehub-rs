import { Head, router } from '@inertiajs/react';
import { useState } from 'react';

import AdminLayout from '../../components/AdminLayout';
import type { AdminOrder } from './Orders';
import { CopyChip } from './Orders';

interface Payment {
    method_name: string;
    user_number: string;
    amount: string;
}

interface Props {
    order: AdminOrder;
    payments: Payment[];
    screenshot_url: string | null;
}

function xsrfToken(): string {
    const match = document.cookie.match(/XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : '';
}

const STATUS_LABEL: Record<string, string> = {
    pending: 'Pending',
    approved: 'Approved',
    cancelled: 'Cancelled',
};

/** Admin order detail — the source change form's order card
 * (coins/templates/admin/coins/order/_order_card.html). */
export default function AdminOrderDetail({ order, payments, screenshot_url }: Props) {
    const [busy, setBusy] = useState(false);

    const quick = async (action: 'approve' | 'cancel') => {
        setBusy(true);
        await fetch(`/admin/coins/order/${order.order_id}/quick-action/`, {
            method: 'POST',
            credentials: 'same-origin',
            headers: {
                'Content-Type': 'application/json',
                'X-XSRF-TOKEN': xsrfToken(),
                'X-Requested-With': 'XMLHttpRequest',
            },
            body: JSON.stringify({ action }),
        });
        router.reload();
        setBusy(false);
    };

    return (
        <AdminLayout current="/admin/orders/">
            <Head title={`Admin · Order #${order.order_id}`} />
            <div className="admin-orders mx-auto max-w-[680px] py-8">
                <h1 className="adm-title">
                    Order <span>#{order.order_id}</span>
                </h1>

                <div className={`order-card is-${order.status}`}>
                    <div className="order-card-header">
                        <div className="order-id-wrap">
                            <div className="order-id-label">Order</div>
                            <div className="order-id-num">#{order.order_id}</div>
                        </div>
                        <span className={`status-badge status-${order.status}`}>
                            {STATUS_LABEL[order.status] ?? order.status}
                        </span>
                    </div>

                    {screenshot_url ? (
                        <div style={{ background: 'var(--surface2)', textAlign: 'center' }}>
                            <img
                                src={screenshot_url}
                                alt="Order screenshot"
                                style={{ maxWidth: '320px', width: '100%', display: 'inline-block' }}
                            />
                        </div>
                    ) : (
                        <div className="no-screenshot-placeholder">
                            <i className="fas fa-file" /> No screenshot
                        </div>
                    )}

                    {order.group_send_state === 'sending' && (
                        <div className="adm-note" style={{ margin: '0.75rem 1rem 0' }}>
                            <i className="fas fa-paper-plane" /> Sending screenshot to the Telegram group
                            {order.group_send_started_at ? ` since ${order.group_send_started_at}` : ''}… If this stays
                            here, the server stopped mid-send and the screenshot was not delivered — ask the seller to
                            send it again.
                        </div>
                    )}

                    {order.group_send_state === 'sent' && (
                        <div className="adm-success" style={{ margin: '0.75rem 1rem 0' }}>
                            <i className="fas fa-circle-check" /> Screenshot sent to the Telegram group.
                        </div>
                    )}

                    {order.group_send_state === 'failed' && (
                        <div className="adm-error" style={{ margin: '0.75rem 1rem 0' }}>
                            <i className="fas fa-triangle-exclamation" /> Telegram group send failed
                            {order.group_send_error ? `: ${order.group_send_error}` : ''}. The screenshot was not
                            delivered to the admin group (the order itself is saved). This usually means the bot is not
                            a member of the group.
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
                            <span className="order-row-label">Payment</span>
                            <span className="order-row-val" style={{ flex: 1 }}>
                                {payments.length > 0 ? (
                                    payments.map((p, i) => (
                                        <div key={i} className="number-row">
                                            <span className="method-label-sm">{p.method_name}</span>
                                            <CopyChip
                                                text={p.user_number}
                                                display={p.user_number}
                                                className="number-chip"
                                            />
                                            <span style={{ color: 'var(--muted)', fontSize: '12px' }}>৳{p.amount}</span>
                                        </div>
                                    ))
                                ) : (
                                    <span style={{ color: 'var(--muted)', fontStyle: 'italic', fontSize: '12px' }}>
                                        None recorded
                                    </span>
                                )}
                            </span>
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
                            <span className="order-row-val" style={{ color: 'var(--muted)', fontSize: '12px' }}>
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
                                onClick={() => quick('approve')}
                            >
                                <i className="fas fa-check-circle" /> Approve
                            </button>
                        )}
                        {order.status !== 'cancelled' && (
                            <button
                                type="button"
                                disabled={busy}
                                className="btn-cancel"
                                onClick={() => quick('cancel')}
                            >
                                <i className="fas fa-circle-xmark" /> Cancel
                            </button>
                        )}
                    </div>
                </div>
            </div>
        </AdminLayout>
    );
}
