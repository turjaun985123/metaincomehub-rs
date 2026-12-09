import { Head, Link, router } from '@inertiajs/react';
import { useState } from 'react';

import Layout from '../../components/Layout';
import { hashShortcut } from './Home';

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
    status_display?: string;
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

function InfoRow({
    label,
    children,
    plain,
}: {
    label: string;
    children: React.ReactNode;
    plain?: boolean;
}) {
    return (
        <div className="info-row">
            <span className="info-label">{label}</span>
            <span className="info-val" style={plain ? { fontFamily: 'inherit' } : undefined}>
                {children}
            </span>
        </div>
    );
}

const STATUS_LABEL: Record<string, string> = {
    pending: 'Pending',
    approved: 'Approved',
    cancelled: 'Cancelled',
};

/** Source `coins/order_search.html` (masked result card). Markup and
 * classes are the template's own (see resources/css/app.css). */
export default function OrderSearch({ order, error, query }: Props) {
    const [value, setValue] = useState(query);

    return (
        <Layout>
            <Head title="Order Search • MetaIncomeHub" />
            <div className="search-wrapper fade-up">
                <Link href="/coins/" className="back-link">
                    <i className="fas fa-arrow-left text-xs" /> Back to Coin Store
                </Link>

                <div className="search-header">
                    <h1>
                        Track Your <span>Order</span>
                    </h1>
                    <p>Enter your Order ID to check its status</p>
                </div>

                <form
                    className="search-form"
                    onSubmit={(e) => {
                        e.preventDefault();
                        router.get('/coins/search/', { order_id: value });
                    }}
                >
                    <div className="search-input-wrap">
                        <input
                            type="text"
                            name="order_id"
                            value={value}
                            onChange={(e) => setValue(e.target.value)}
                            onKeyDown={(e) => hashShortcut(e, setValue)}
                            placeholder="e.g. MIH-XXXXXXXXXX"
                            required
                        />
                        <button type="submit" className="search-btn">
                            <i className="fas fa-search text-xs" /> Search
                        </button>
                    </div>
                </form>

                {error && (
                    <div className="error-msg">
                        <i className="fas fa-exclamation-circle text-xs" /> {error}
                    </div>
                )}

                {order && (
                    <div className="result-card">
                        <div className="result-header">
                            <div className="result-id">
                                Order <span>#{order.order_id}</span>
                            </div>
                            <span className={`status-badge status-${order.status}`}>
                                {order.status_display ?? STATUS_LABEL[order.status] ?? order.status}
                            </span>
                        </div>

                        <div className="result-body">
                            <InfoRow label="Coin" plain>
                                {order.coin_name}
                            </InfoRow>
                            <InfoRow label="Telegram">@{order.masked_username}</InfoRow>
                            <InfoRow label="Amount" plain>
                                {order.coin_amount} coins
                            </InfoRow>
                            {order.has_sender_token && <InfoRow label={order.sender_token_label}>********</InfoRow>}
                            <InfoRow label="Payout" plain>
                                {order.masked_payments.length > 0 ? (
                                    <>
                                        {order.masked_payments.map((p) => (
                                            <div key={p.method_name}>
                                                {p.method_name}: {p.user_number}
                                            </div>
                                        ))}
                                    </>
                                ) : (
                                    'None recorded'
                                )}
                            </InfoRow>
                            <InfoRow label="Total" plain>
                                <span style={{ color: 'var(--accent)', fontWeight: 700 }}>৳ {order.total_amount}</span>
                            </InfoRow>
                            <InfoRow label="Date" plain>
                                <span style={{ color: 'var(--muted)', fontSize: '12px' }}>{order.created_at}</span>
                            </InfoRow>
                        </div>

                        <div className="result-footer">
                            {order.status === 'pending' && (
                                <div className="status-msg">
                                    Your order is <strong className="pending-text">Pending Review</strong> — we&apos;ll
                                    process it soon.
                                </div>
                            )}
                            {order.status === 'approved' && (
                                <div className="status-msg">
                                    Your order has been <strong className="approved-text">Approved</strong> — payout
                                    should be on its way!
                                </div>
                            )}
                            {order.status === 'cancelled' && (
                                <div className="status-msg">
                                    Your order has been <strong className="cancelled-text">Cancelled</strong> — contact
                                    support if you have questions.
                                </div>
                            )}
                        </div>
                    </div>
                )}

                {!order && !error && !query && (
                    <div className="no-result-hint">
                        <div className="hint-icon">
                            <i className="fas fa-search" />
                        </div>
                        <p>Enter your Order ID above to check its status.</p>
                    </div>
                )}
            </div>
        </Layout>
    );
}
