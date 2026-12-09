import { Head } from '@inertiajs/react';

import AdminLayout from '../../components/AdminLayout';

interface Stats {
    total_orders: number;
    approved_revenue: string;
    total_users: number;
    broadcasts_sent: number;
    total_oks: number;
    total_coins: number;
    orders_pending: number;
    orders_approved: number;
    orders_cancelled: number;
}

interface DayOrders {
    date: string;
    label: string;
    count: number;
    approved_amount: string;
}

interface DaySubmissions {
    date: string;
    label: string;
    count: number;
    oks: number;
}

interface CoinStat {
    name: string;
    orders: number;
    approved_amount: string;
}

interface Props {
    stats: Stats;
    orders_by_day: DayOrders[];
    submissions_by_day: DaySubmissions[];
    coin_stats: CoinStat[];
}

const STAT_CARDS: Array<{ label: string; icon: string; value: (stats: Stats) => string }> = [
    { label: 'Total Orders', icon: 'fa-solid fa-receipt', value: (s) => String(s.total_orders) },
    { label: 'Approved Revenue', icon: 'fa-solid fa-bangladeshi-taka-sign', value: (s) => `৳${s.approved_revenue}` },
    { label: 'Telegram Users', icon: 'fa-brands fa-telegram', value: (s) => String(s.total_users) },
    { label: 'Broadcast Messages Sent', icon: 'fa-solid fa-tower-broadcast', value: (s) => String(s.broadcasts_sent) },
    { label: 'Instagram OKs', icon: 'fa-brands fa-instagram', value: (s) => String(s.total_oks) },
    { label: 'Coins', icon: 'fa-solid fa-coins', value: (s) => String(s.total_coins) },
];

const STATUS_SEGMENTS: Array<{
    key: 'orders_pending' | 'orders_approved' | 'orders_cancelled';
    label: string;
    color: string;
}> = [
    { key: 'orders_pending', label: 'Pending', color: '#fbbf24' },
    { key: 'orders_approved', label: 'Approved', color: 'var(--accent)' },
    { key: 'orders_cancelled', label: 'Rejected', color: '#f87171' },
];

/** Vertical CSS bars for a 14-day series. Heights are percentages of
 * the series maximum; empty days keep a thin baseline tick so the
 * axis still reads as a chart. */
function BarChart({ values, labels, counts }: { values: number[]; labels: string[]; counts: string[] }) {
    const max = Math.max(...values, 0);
    return (
        <div className="ana-chart" role="img" aria-label="Daily activity chart">
            {values.map((value, i) => (
                <div className="ana-col" key={labels[i]}>
                    <span className="ana-col-count">{counts[i]}</span>
                    <div className="ana-bar-track">
                        <div
                            className={`ana-bar${value === 0 ? ' is-empty' : ''}`}
                            style={{
                                height: max > 0 && value > 0 ? `${Math.max((value / max) * 100, 6)}%` : undefined,
                            }}
                        />
                    </div>
                    <span className="ana-col-label">{labels[i]}</span>
                </div>
            ))}
        </div>
    );
}

export default function AdminAnalytics({ stats, orders_by_day, submissions_by_day, coin_stats }: Props) {
    const statusTotal = stats.orders_pending + stats.orders_approved + stats.orders_cancelled;
    const activeDays = orders_by_day.filter((day) => day.count > 0);

    return (
        <AdminLayout current="/admin/analytics/">
            <Head title="Admin · Analytics" />
            <div className="mx-auto max-w-[1100px] px-4 py-8 sm:px-6">
                <h1 className="adm-title">
                    Admin · <span>Analytics</span>
                </h1>

                {/* Headline counters */}
                <div className="grid grid-cols-2 gap-4 md:grid-cols-3">
                    {STAT_CARDS.map((card) => (
                        <div key={card.label} className="adm-card">
                            <div className="flex items-start justify-between gap-2">
                                <div
                                    className="font-display text-3xl font-extrabold"
                                    style={{ color: 'var(--accent)' }}
                                >
                                    {card.value(stats)}
                                </div>
                                <i className={card.icon} style={{ color: 'var(--muted)', marginTop: '0.35rem' }} />
                            </div>
                            <div className="adm-muted" style={{ marginTop: '0.25rem' }}>
                                {card.label}
                            </div>
                        </div>
                    ))}
                </div>

                {/* Orders — last 14 days */}
                <h2 className="mt-8 mb-3 font-display text-base font-bold">Orders — last 14 days</h2>
                <div className="adm-card">
                    <BarChart
                        values={orders_by_day.map((day) => day.count)}
                        labels={orders_by_day.map((day) => day.label)}
                        counts={orders_by_day.map((day) => (day.count > 0 ? String(day.count) : ''))}
                    />
                    {activeDays.length > 0 ? (
                        <div className="mt-4 flex flex-wrap gap-2">
                            {activeDays.map((day) => (
                                <span key={day.date} className="ana-chip">
                                    {day.label} · {day.count} order{day.count === 1 ? '' : 's'} · ৳{day.approved_amount}{' '}
                                    approved
                                </span>
                            ))}
                        </div>
                    ) : (
                        <p className="adm-muted mt-4" style={{ textAlign: 'center' }}>
                            No orders in the last 14 days.
                        </p>
                    )}

                    {/* Status split */}
                    <div className="ana-split" aria-hidden="true">
                        {statusTotal > 0 ? (
                            STATUS_SEGMENTS.map((segment) =>
                                stats[segment.key] > 0 ? (
                                    <div
                                        key={segment.key}
                                        style={{
                                            width: `${(stats[segment.key] / statusTotal) * 100}%`,
                                            background: segment.color,
                                        }}
                                    />
                                ) : null,
                            )
                        ) : (
                            <div style={{ width: '100%', background: 'var(--border)' }} />
                        )}
                    </div>
                    <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1">
                        {STATUS_SEGMENTS.map((segment) => (
                            <span key={segment.key} className="adm-muted">
                                <span className="ana-dot" style={{ background: segment.color }} />
                                {segment.label}: <strong style={{ color: 'var(--fg)' }}>{stats[segment.key]}</strong>
                            </span>
                        ))}
                    </div>
                </div>

                {/* Per-coin performance */}
                <h2 className="mt-8 mb-3 font-display text-base font-bold">Coins</h2>
                {coin_stats.length > 0 ? (
                    <div style={{ overflowX: 'auto' }}>
                        <table className="adm-table">
                            <thead>
                                <tr>
                                    <th>Coin</th>
                                    <th>Orders</th>
                                    <th>Approved</th>
                                </tr>
                            </thead>
                            <tbody>
                                {coin_stats.map((coin) => (
                                    <tr key={coin.name}>
                                        <td className="font-display font-bold">{coin.name}</td>
                                        <td>{coin.orders}</td>
                                        <td>৳{coin.approved_amount}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                ) : (
                    <div className="adm-card" style={{ padding: '1.5rem 1rem', textAlign: 'center' }}>
                        <p className="adm-muted">No coins yet — add a coin and its sales will appear here.</p>
                    </div>
                )}

                {/* Instagram — last 14 days */}
                <h2 className="mt-8 mb-3 font-display text-base font-bold">Instagram — last 14 days</h2>
                <div className="adm-card">
                    <BarChart
                        values={submissions_by_day.map((day) => day.count)}
                        labels={submissions_by_day.map((day) => day.label)}
                        counts={submissions_by_day.map((day) => (day.count > 0 ? String(day.count) : ''))}
                    />
                    <p className="adm-muted mt-4">
                        {submissions_by_day.reduce((sum, day) => sum + day.count, 0)} submissions ·{' '}
                        {submissions_by_day.reduce((sum, day) => sum + day.oks, 0)} OKs in this window ·{' '}
                        {stats.total_oks} OKs all time
                    </p>
                </div>
            </div>
        </AdminLayout>
    );
}
