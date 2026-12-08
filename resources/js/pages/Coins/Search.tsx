import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import Layout from '../../components/Layout';

interface MaskedPayment {
    method_name: string;
    user_number: string;
}

interface OrderView {
    order_id: string;
    coin_name: string;
    coin_amount: number;
    total_amount: string;
    status: string;
    created_at: string;
    has_sender_token: boolean;
    sender_token_label: string;
    masked_username: string;
    masked_payments: MaskedPayment[];
}

interface Props {
    order: OrderView | null;
    error: string | null;
    query: string;
}

const STATUS_STYLES: Record<string, { background: string; color: string; border: string }> = {
    pending: {
        background: 'rgba(245,158,11,0.15)',
        color: '#fbbf24',
        border: '1px solid rgba(245,158,11,0.3)',
    },
    approved: {
        background: 'rgba(0,230,138,0.12)',
        color: '#00e68a',
        border: '1px solid rgba(0,230,138,0.3)',
    },
    cancelled: {
        background: 'rgba(239,68,68,0.12)',
        color: '#f87171',
        border: '1px solid rgba(239,68,68,0.3)',
    },
};

function InfoRow({ label, children }: { label: string; children: React.ReactNode }) {
    return (
        <div className="mb-3 flex items-start gap-3 text-sm last:mb-0">
            <span
                className="min-w-[90px] shrink-0 pt-0.5 text-xs font-semibold tracking-wide uppercase"
                style={{ color: 'var(--muted)' }}
            >
                {label}
            </span>
            <span className="font-medium">{children}</span>
        </div>
    );
}

/** Source `coins/order_search.html` (masked result card). */
export default function OrderSearch({ order, error, query }: Props) {
    const [value, setValue] = useState(query);

    return (
        <Layout>
            <div className="mx-auto max-w-[640px] py-8">
                <Link
                    href="/coins/"
                    className="inline-flex items-center gap-2 py-4 pb-6 text-sm"
                    style={{ color: 'var(--muted)' }}
                >
                    <i className="fas fa-arrow-left text-xs" /> Back to Coin Store
                </Link>

                <div className="mb-8 text-center">
                    <h1 className="mb-2 font-display text-3xl font-extrabold">
                        Track Your <span style={{ color: 'var(--accent)' }}>Order</span>
                    </h1>
                    <p className="text-sm" style={{ color: 'var(--muted)' }}>
                        Enter your Order ID to check its status
                    </p>
                </div>

                <form
                    className="mb-8"
                    onSubmit={(e) => {
                        e.preventDefault();
                        router.get('/coins/search/', { order_id: value });
                    }}
                >
                    <div className="flex gap-2">
                        <input
                            type="text"
                            value={value}
                            onChange={(e) => setValue(e.target.value)}
                            placeholder="e.g. MIH-XXXXXXXXXX"
                            required
                            className="flex-1 rounded-xl px-4 py-3 outline-none"
                            style={{
                                background: '#151d2e',
                                border: '1.5px solid var(--border)',
                                color: 'var(--fg)',
                            }}
                        />
                        <button
                            type="submit"
                            className="rounded-xl px-6 font-display font-bold whitespace-nowrap"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            <i className="fas fa-search mr-1 text-xs" /> Search
                        </button>
                    </div>
                </form>

                {error && (
                    <div
                        className="mb-6 rounded-xl px-5 py-4 text-center text-sm"
                        style={{
                            background: 'rgba(239,68,68,0.1)',
                            border: '1px solid rgba(239,68,68,0.3)',
                            color: '#fca5a5',
                        }}
                    >
                        <i className="fas fa-exclamation-circle mr-1 text-xs" /> {error}
                    </div>
                )}

                {order && (
                    <div
                        className="mb-6 overflow-hidden rounded-2xl"
                        style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                    >
                        <div
                            className="flex items-center justify-between px-6 py-5"
                            style={{
                                borderBottom: '1px solid var(--border)',
                                background: 'linear-gradient(135deg, rgba(0,230,138,0.04), transparent)',
                            }}
                        >
                            <div className="font-display text-xl font-extrabold">
                                Order <span style={{ color: 'var(--accent)' }}>#{order.order_id}</span>
                            </div>
                            <span
                                className="rounded-full px-3.5 py-1 text-[11px] font-bold tracking-wide uppercase"
                                style={STATUS_STYLES[order.status] ?? STATUS_STYLES.pending}
                            >
                                {order.status}
                            </span>
                        </div>

                        <div className="px-6 py-5">
                            <InfoRow label="Coin">
                                <span>{order.coin_name}</span>
                            </InfoRow>
                            <InfoRow label="Telegram">
                                <span className="font-mono tracking-wide">@{order.masked_username}</span>
                            </InfoRow>
                            <InfoRow label="Amount">
                                <span>{order.coin_amount} coins</span>
                            </InfoRow>
                            {order.has_sender_token && (
                                <InfoRow label={order.sender_token_label}>
                                    <span className="font-mono tracking-wide">********</span>
                                </InfoRow>
                            )}
                            <InfoRow label="Payout">
                                {order.masked_payments.length > 0 ? (
                                    <span>
                                        {order.masked_payments.map((p) => (
                                            <div key={p.method_name} className="font-mono tracking-wide">
                                                {p.method_name}: {p.user_number}
                                            </div>
                                        ))}
                                    </span>
                                ) : (
                                    <span>None recorded</span>
                                )}
                            </InfoRow>
                            <InfoRow label="Total">
                                <span className="font-bold" style={{ color: 'var(--accent)' }}>
                                    ৳ {order.total_amount}
                                </span>
                            </InfoRow>
                            <InfoRow label="Date">
                                <span className="text-xs" style={{ color: 'var(--muted)' }}>
                                    {order.created_at}
                                </span>
                            </InfoRow>
                        </div>

                        <div
                            className="px-6 py-4 text-center"
                            style={{ borderTop: '1px solid var(--border)', background: 'rgba(0,0,0,0.1)' }}
                        >
                            {order.status === 'pending' && (
                                <div className="text-sm" style={{ color: 'var(--muted)' }}>
                                    Your order is{' '}
                                    <strong className="font-bold" style={{ color: '#fbbf24' }}>
                                        Pending Review
                                    </strong>{' '}
                                    — we&apos;ll process it soon.
                                </div>
                            )}
                            {order.status === 'approved' && (
                                <div className="text-sm" style={{ color: 'var(--muted)' }}>
                                    Your order has been{' '}
                                    <strong className="font-bold" style={{ color: 'var(--accent)' }}>
                                        Approved
                                    </strong>{' '}
                                    — payout should be on its way!
                                </div>
                            )}
                            {order.status === 'cancelled' && (
                                <div className="text-sm" style={{ color: 'var(--muted)' }}>
                                    Your order has been{' '}
                                    <strong className="font-bold" style={{ color: '#f87171' }}>
                                        Cancelled
                                    </strong>{' '}
                                    — contact support if you have questions.
                                </div>
                            )}
                        </div>
                    </div>
                )}

                {!order && !error && !query && (
                    <div className="py-12 text-center" style={{ color: 'var(--muted)' }}>
                        <div className="mb-4 text-4xl opacity-50">
                            <i className="fas fa-search" />
                        </div>
                        <p>Enter your Order ID above to check its status.</p>
                    </div>
                )}
            </div>
        </Layout>
    );
}
