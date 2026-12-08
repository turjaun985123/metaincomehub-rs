import { Link } from '@inertiajs/react';
import { useState } from 'react';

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
}

const STATUS_STYLES: Record<string, { background: string; color: string }> = {
    pending: { background: 'rgba(245,158,11,0.15)', color: '#f59e0b' },
    approved: { background: 'rgba(16,185,129,0.15)', color: '#10b981' },
    cancelled: { background: 'rgba(239,68,68,0.15)', color: '#ef4444' },
};

/** Source `telegram_auth/history.html`: Orders / Submissions tabs. */
export default function History({ orders, submission_groups }: Props) {
    const [tab, setTab] = useState<'orders' | 'submissions'>('orders');

    return (
        <Layout>
            <div className="mx-auto max-w-[800px] py-8">
                <Link
                    href="/api/auth/profile/"
                    className="mb-4 inline-flex items-center gap-2 text-sm text-[#6b7a99]"
                >
                    <i className="fas fa-arrow-left text-xs" /> Back to Profile
                </Link>
                <div className="mb-8">
                    <h2 className="font-display text-3xl font-extrabold">History</h2>
                    <p className="mt-1 text-sm text-[#6b7a99]">
                        {orders.total} coin orders · {submission_groups.length} submission days
                    </p>
                </div>

                <div className="mb-6 flex border-b-2 border-[rgba(107,122,153,0.15)]">
                    {(
                        [
                            ['orders', 'Coin Orders'],
                            ['submissions', 'Submissions'],
                        ] as const
                    ).map(([key, label]) => (
                        <button
                            key={key}
                            type="button"
                            onClick={() => setTab(key)}
                            className="flex-1 px-4 py-3 font-display text-sm font-semibold"
                            style={{
                                color: tab === key ? 'var(--accent)' : 'var(--muted)',
                                borderBottom:
                                    tab === key ? '2px solid var(--accent)' : '2px solid transparent',
                                marginBottom: -2,
                            }}
                        >
                            {label}
                        </button>
                    ))}
                </div>

                {tab === 'orders' ? (
                    <div>
                        {orders.data.length === 0 ? (
                            <div className="py-12 text-center text-[#6b7a99]">
                                <i className="fas fa-coins mb-3 text-4xl opacity-40" />
                                <p className="text-sm">No coin orders yet.</p>
                            </div>
                        ) : (
                            orders.data.map((order) => (
                                <div key={order.id} className="glass-card mb-3 rounded-[14px] px-6 py-5">
                                    <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
                                        <span className="font-display font-bold text-brand-400">
                                            {order.order_id}
                                        </span>
                                        <span
                                            className="rounded-full px-2.5 py-0.5 text-[0.7rem] font-bold tracking-wide uppercase"
                                            style={STATUS_STYLES[order.status] ?? STATUS_STYLES.pending}
                                        >
                                            {order.status}
                                        </span>
                                    </div>
                                    <div className="flex flex-wrap gap-x-6 gap-y-1 text-[0.82rem] text-[#6b7a99]">
                                        <span>
                                            Amount: <strong className="text-[#e8ecf4]">{order.coin_amount}</strong>
                                        </span>
                                        <span>
                                            Total: <strong className="text-[#e8ecf4]">{order.total_amount}</strong>
                                        </span>
                                        <span>
                                            Date: <strong className="text-[#e8ecf4]">{order.created_at}</strong>
                                        </span>
                                    </div>
                                </div>
                            ))
                        )}
                        {orders.last_page > 1 ? (
                            <div className="mt-4 flex items-center justify-center gap-2">
                                {orders.prev_page_url ? (
                                    <Link
                                        href={orders.prev_page_url}
                                        className="glass-card flex h-9 w-9 items-center justify-center rounded-[10px]"
                                    >
                                        &lsaquo;
                                    </Link>
                                ) : null}
                                <span className="text-sm text-[#6b7a99]">
                                    Page {orders.current_page} of {orders.last_page}
                                </span>
                                {orders.next_page_url ? (
                                    <Link
                                        href={orders.next_page_url}
                                        className="glass-card flex h-9 w-9 items-center justify-center rounded-[10px]"
                                    >
                                        &rsaquo;
                                    </Link>
                                ) : null}
                            </div>
                        ) : null}
                    </div>
                ) : (
                    <div>
                        {submission_groups.length === 0 ? (
                            <div className="py-12 text-center text-[#6b7a99]">
                                <i className="fab fa-instagram mb-3 text-4xl opacity-40" />
                                <p className="text-sm">No submissions yet.</p>
                            </div>
                        ) : (
                            submission_groups.map((group) => (
                                <div
                                    key={`${group.session_id}-${group.target_date}`}
                                    className="glass-card mb-3 rounded-[14px] px-6 py-5"
                                >
                                    <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
                                        <span className="font-display font-bold">{group.session_title}</span>
                                        <span className="text-xs text-[#6b7a99]">{group.target_date}</span>
                                    </div>
                                    <div className="flex flex-wrap gap-x-6 gap-y-1 text-[0.82rem] text-[#6b7a99]">
                                        <span>
                                            IDs: <strong className="text-[#e8ecf4]">{group.total_ids}</strong>
                                        </span>
                                        <span>
                                            OK: <strong className="text-[#e8ecf4]">{group.total_ok}</strong>
                                        </span>
                                        <span>
                                            Files: <strong className="text-[#e8ecf4]">{group.file_count}</strong>
                                        </span>
                                        <span>
                                            Report:{' '}
                                            <strong className="text-[#e8ecf4]">
                                                {group.report_processed ? 'Processed' : 'Pending'}
                                            </strong>
                                        </span>
                                    </div>
                                </div>
                            ))
                        )}
                    </div>
                )}
            </div>
        </Layout>
    );
}
