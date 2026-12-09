import { Head, Link } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import Layout from '../../components/Layout';

interface Order {
    id: number;
    order_id: string;
    coin_id: number;
    telegram_username: string;
    coin_amount: number;
    total_amount: string;
    status: string;
    created_at: string;
    screenshot_telegram_file_id: string;
    screenshot_url: string;
}

interface OrderPage {
    data: Order[];
    total: number;
    current_page: number;
    last_page: number;
    prev_page_url: string | null;
    next_page_url: string | null;
}

interface SubmissionGroup {
    session_title: string;
    session_id: number;
    target_date: string;
    total_ids: number;
    total_ok: number;
    file_count: number;
    report_processed: boolean;
}

interface Props {
    orders: OrderPage;
    submission_groups: SubmissionGroup[];
    coin_names: Record<number, string>;
}

const STATUS_LABEL: Record<string, string> = {
    pending: 'Pending',
    approved: 'Approved',
    cancelled: 'Cancelled',
};

function OrderCard({ order, coinName }: { order: Order; coinName: string }) {
    const [split, setSplit] = useState('');
    const photoSrc = order.screenshot_telegram_file_id
        ? `/coins/order/${order.order_id}/screenshot/`
        : order.screenshot_url;

    return (
        <div className={`order-card${split ? ` ${split}` : ''}`}>
            <div className="card-layout">
                {photoSrc && (
                    <div className="card-photo">
                        <a href={photoSrc} target="_blank" rel="noopener noreferrer">
                            <img
                                src={photoSrc}
                                alt="Order screenshot"
                                loading="lazy"
                                onLoad={(e) => {
                                    const img = e.currentTarget;
                                    // Mirrors the original template's script
                                    // (wide image → stacked, tall → side-by-side).
                                    setSplit(
                                        img.naturalWidth > img.naturalHeight ? 'split-portrait' : 'split-landscape',
                                    );
                                }}
                                onError={() => setSplit('split-landscape')}
                            />
                        </a>
                    </div>
                )}
                <div className="card-details">
                    <div className="card-header">
                        <span className="card-id">{order.order_id}</span>
                        <span className={`status-badge status-${order.status}`}>
                            {STATUS_LABEL[order.status] ?? order.status}
                        </span>
                    </div>
                    <div className="card-info">
                        <div className="info-row">
                            <span className="info-label">Coin</span>
                            <span className="info-value">{coinName}</span>
                        </div>
                        <div className="info-row">
                            <span className="info-label">Amount</span>
                            <span className="info-value">{Math.round(order.coin_amount / 1000)}K</span>
                        </div>
                        <div className="info-row">
                            <span className="info-label">Total</span>
                            <span className="info-value">{order.total_amount}</span>
                        </div>
                        <div className="info-row">
                            <span className="info-label">Date</span>
                            <span className="info-value">{order.created_at}</span>
                        </div>
                    </div>
                </div>
            </div>

            {order.status === 'approved' && (
                <div className="admin-response approved">
                    <i className="fas fa-check-circle" /> <strong>Admin Response:</strong> Your order has been{' '}
                    <strong>approved</strong>. Payment will be processed.
                </div>
            )}
            {order.status === 'cancelled' && (
                <div className="admin-response cancelled">
                    <i className="fas fa-times-circle" /> <strong>Admin Response:</strong> Your order has been{' '}
                    <strong>rejected</strong>. Please contact support if you have questions.
                </div>
            )}
        </div>
    );
}

/** Source `telegram_auth/history.html`: Orders / Submissions tabs with
 * hash-synced tab state, screenshot split cards and numbered pagination.
 * Markup and classes are the template's own (see resources/css/app.css). */
export default function History({ orders, submission_groups, coin_names }: Props) {
    const [tab, setTab] = useState<'orders' | 'submissions'>('orders');

    useEffect(() => {
        if (window.location.hash === '#submissions') setTab('submissions');
        else if (window.location.hash === '#orders') setTab('orders');
    }, []);

    const switchTab = (next: 'orders' | 'submissions') => {
        setTab(next);
        window.history.replaceState(null, '', `#${next}`);
    };

    const pageNumbers: number[] = [];
    for (let n = orders.current_page - 2; n <= orders.current_page + 2; n++) {
        if (n >= 1 && n <= orders.last_page) pageNumbers.push(n);
    }

    return (
        <Layout>
            <Head title="History | MetaIncomeHub" />
            <div className="history-wrap">
                <Link href="/api/auth/profile/" className="back-link">
                    <i className="fas fa-arrow-left text-xs" /> Back to Profile
                </Link>

                <div className="history-header">
                    <h2>Activity History</h2>
                    <p>All your orders and submissions in one place</p>
                </div>

                <div className="tab-bar">
                    <button
                        type="button"
                        className={`tab-btn${tab === 'orders' ? ' active' : ''}`}
                        onClick={() => switchTab('orders')}
                    >
                        Coin Orders ({orders.total})
                    </button>
                    <button
                        type="button"
                        className={`tab-btn${tab === 'submissions' ? ' active' : ''}`}
                        onClick={() => switchTab('submissions')}
                    >
                        Submissions ({submission_groups.length})
                    </button>
                </div>

                <div className={`tab-panel${tab === 'orders' ? ' active' : ''}`}>
                    {orders.data.length > 0 ? (
                        <>
                            {orders.data.map((order) => (
                                <OrderCard key={order.id} order={order} coinName={coin_names[order.coin_id] ?? ''} />
                            ))}
                            {orders.last_page > 1 && (
                                <nav className="pagination-nav">
                                    {orders.current_page > 1 && (
                                        <Link href={`?page=${orders.current_page - 1}#orders`} className="page-arrow">
                                            &lsaquo;
                                        </Link>
                                    )}
                                    {pageNumbers.map((n) =>
                                        n === orders.current_page ? (
                                            <span key={n} className="page-current">
                                                {n}
                                            </span>
                                        ) : (
                                            <Link key={n} href={`?page=${n}#orders`} className="page-link">
                                                {n}
                                            </Link>
                                        ),
                                    )}
                                    {orders.current_page < orders.last_page && (
                                        <Link href={`?page=${orders.current_page + 1}#orders`} className="page-arrow">
                                            &rsaquo;
                                        </Link>
                                    )}
                                </nav>
                            )}
                        </>
                    ) : (
                        <div className="empty-state">
                            <i className="fas fa-receipt" />
                            <p>No orders yet.</p>
                        </div>
                    )}
                </div>

                <div className={`tab-panel${tab === 'submissions' ? ' active' : ''}`}>
                    {submission_groups.length > 0 ? (
                        submission_groups.map((group) => (
                            <div key={`${group.session_id}-${group.target_date}`} className="submission-card">
                                <div className="card-header">
                                    <span className="card-id">{group.session_title}</span>
                                    <span style={{ fontSize: '0.8rem', color: 'var(--muted)' }}>
                                        {group.target_date}
                                    </span>
                                </div>
                                <div className="card-row">
                                    <span>
                                        <strong>Total IDs:</strong> {group.total_ids}
                                    </span>
                                    <span>
                                        <strong>Files:</strong> {group.file_count}
                                    </span>
                                    <span>
                                        {group.report_processed ? (
                                            <>
                                                <strong>OK:</strong>{' '}
                                                <span style={{ color: '#10b981' }}>{group.total_ok}</span>
                                            </>
                                        ) : (
                                            <>
                                                <strong>Status:</strong>{' '}
                                                <span style={{ color: '#f59e0b' }}>Report Pending</span>
                                            </>
                                        )}
                                    </span>
                                </div>
                            </div>
                        ))
                    ) : (
                        <div className="empty-state">
                            <i className="fas fa-file-excel" />
                            <p>No submissions yet.</p>
                        </div>
                    )}
                </div>
            </div>
        </Layout>
    );
}
