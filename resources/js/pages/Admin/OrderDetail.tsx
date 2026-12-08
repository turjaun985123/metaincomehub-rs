import { router } from '@inertiajs/react';
import { useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';
import type { AdminOrder } from './Orders';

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

/** Admin order detail — the source change form's order card. */
export default function AdminOrderDetail({ order, payments, screenshot_url }: Props) {
    const [busy, setBusy] = useState(false);
    const [copied, setCopied] = useState('');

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

    const copy = (value: string) => {
        void navigator.clipboard.writeText(value);
        setCopied(value);
        setTimeout(() => setCopied(''), 1500);
    };

    return (
        <Layout>
            <div className="mx-auto max-w-[680px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Order <span style={{ color: 'var(--accent)' }}>#{order.order_id}</span>
                </h1>
                <AdminNav current="/admin/orders/" />

                <div
                    className="rounded-2xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    {screenshot_url && (
                        <img
                            src={screenshot_url}
                            alt="Order screenshot"
                            className="mb-4 w-full max-w-[320px] rounded-[10px]"
                            style={{ border: '2px solid var(--border)' }}
                        />
                    )}
                    <div className="flex flex-col gap-2 text-sm" style={{ color: 'var(--muted)' }}>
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
                            Status: <b style={{ color: 'var(--fg)' }}>{order.status}</b> · {order.created_at}
                        </span>
                        {order.sender_token && (
                            <span>
                                Sender token:{' '}
                                <code
                                    className="rounded-md px-2 py-0.5 text-xs"
                                    style={{ background: 'rgba(139,92,246,0.15)', color: '#a78bfa' }}
                                >
                                    {order.sender_token}
                                </code>
                            </span>
                        )}
                    </div>

                    {payments.length > 0 && (
                        <div className="mt-4 border-t pt-4" style={{ borderColor: 'var(--border)' }}>
                            <div className="mb-2 font-display font-bold">Payments</div>
                            {payments.map((p, i) => (
                                <div key={i} className="mb-1.5 flex items-center gap-2.5 text-sm">
                                    <span className="font-semibold" style={{ color: 'var(--muted)' }}>
                                        {p.method_name}:
                                    </span>
                                    <code
                                        className="rounded-md px-2.5 py-1 text-sm tracking-wider"
                                        style={{ background: 'rgba(255,255,255,0.06)' }}
                                    >
                                        {p.user_number}
                                    </code>
                                    <button
                                        type="button"
                                        onClick={() => copy(p.user_number)}
                                        className="rounded-md px-2.5 py-1 text-xs font-semibold"
                                        style={{ background: '#3b82f6', color: '#fff' }}
                                    >
                                        {copied === p.user_number ? 'Copied!' : 'Copy'}
                                    </button>
                                    <span style={{ color: 'var(--muted)' }}>৳{p.amount}</span>
                                </div>
                            ))}
                        </div>
                    )}

                    {order.status === 'pending' && (
                        <div className="mt-5 flex gap-2">
                            <button
                                type="button"
                                disabled={busy}
                                onClick={() => quick('approve')}
                                className="rounded-lg px-4 py-2 text-sm font-semibold"
                                style={{ background: 'var(--accent)', color: '#0a0e17' }}
                            >
                                <i className="fas fa-check mr-1.5" /> Approve
                            </button>
                            <button
                                type="button"
                                disabled={busy}
                                onClick={() => quick('cancel')}
                                className="rounded-lg px-4 py-2 text-sm font-semibold"
                                style={{ background: 'rgba(239,68,68,0.12)', color: '#f87171' }}
                            >
                                <i className="fas fa-xmark mr-1.5" /> Cancel
                            </button>
                        </div>
                    )}
                </div>
            </div>
        </Layout>
    );
}
