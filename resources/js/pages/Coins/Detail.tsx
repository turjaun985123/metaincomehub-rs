import { Link } from '@inertiajs/react';

import Layout from '../../components/Layout';
import type { CoinView } from './Home';
import { CopyButton } from './Home';

interface Props {
    coin: CoinView;
}

/** Source `coins/coin_detail.html`. */
export default function CoinDetail({ coin }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-[760px] py-8">
                <Link
                    href="/coins/"
                    className="inline-flex items-center gap-2 py-4 pb-6 text-sm"
                    style={{ color: 'var(--muted)' }}
                >
                    <i className="fas fa-arrow-left text-xs" /> Back to all coins
                </Link>

                <div className="mb-8 text-center">
                    {coin.image_url ? (
                        <img
                            src={coin.image_url}
                            alt={coin.name}
                            className="mb-4 inline-block h-20 w-20 rounded-2xl object-cover"
                            style={{ border: '1px solid var(--accent)' }}
                        />
                    ) : (
                        <div
                            className="mb-4 inline-flex h-20 w-20 items-center justify-center rounded-2xl text-5xl"
                            style={{
                                background: 'var(--accent-dim)',
                                border: '1px solid var(--accent)',
                                color: 'var(--accent)',
                            }}
                        >
                            <i className="fas fa-coins" />
                        </div>
                    )}
                    <h1 className="font-display text-4xl font-extrabold tracking-tight">{coin.name}</h1>
                </div>

                {coin.description && (
                    <div
                        className="mb-8 rounded-2xl p-6 leading-relaxed whitespace-pre-line"
                        style={{
                            background: 'var(--card)',
                            border: '1px solid var(--border)',
                            color: 'var(--muted)',
                        }}
                    >
                        {coin.description}
                    </div>
                )}

                {coin.receiver_accounts.length > 0 && (
                    <>
                        <div className="mb-4 flex items-center gap-2 font-display text-lg font-bold">
                            <i className="fas fa-user-check text-xs" style={{ color: 'var(--accent)' }} />
                            Send Your Coins To
                        </div>
                        <div
                            className="mb-8 rounded-2xl p-5"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                        >
                            <p className="mb-4 text-sm" style={{ color: 'var(--muted)' }}>
                                Send your coins to one of these admin accounts{' '}
                                <strong style={{ color: 'var(--fg)' }}>before submitting the form.</strong>
                            </p>
                            {coin.receiver_accounts.map((account) => (
                                <div
                                    key={account.id}
                                    className="mb-2.5 flex items-center justify-between gap-4 rounded-[10px] px-4 py-3"
                                    style={{
                                        background: 'var(--accent-dim)',
                                        border: '1px solid rgba(0,230,138,0.2)',
                                    }}
                                >
                                    <div>
                                        <div className="font-display font-bold" style={{ color: 'var(--accent)' }}>
                                            {account.username}
                                        </div>
                                        {account.note && (
                                            <div className="text-xs" style={{ color: 'var(--muted)' }}>
                                                {account.note}
                                            </div>
                                        )}
                                    </div>
                                    <CopyButton username={account.username} />
                                </div>
                            ))}
                        </div>
                    </>
                )}

                <div className="mb-4 flex items-center gap-2 font-display text-lg font-bold">
                    <i className="fas fa-chart-simple text-xs" style={{ color: 'var(--accent)' }} />
                    Pricing Tiers
                </div>

                {coin.tiers.length > 0 ? (
                    <table
                        className="mb-8 w-full overflow-hidden rounded-2xl"
                        style={{
                            background: 'var(--card)',
                            border: '1px solid var(--border)',
                            borderCollapse: 'collapse',
                        }}
                    >
                        <thead>
                            <tr>
                                <th
                                    className="px-4 py-3 text-left font-display text-xs font-bold tracking-wide uppercase"
                                    style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                                >
                                    Amount Range
                                </th>
                                <th
                                    className="px-4 py-3 text-left font-display text-xs font-bold tracking-wide uppercase"
                                    style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                                >
                                    Price per 1,000 Coins
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {coin.tiers.map((tier) => (
                                <tr key={tier.id}>
                                    <td className="px-4 py-4" style={{ borderTop: '1px solid var(--border)' }}>
                                        {tier.display_range}
                                    </td>
                                    <td className="px-4 py-4" style={{ borderTop: '1px solid var(--border)' }}>
                                        <span
                                            className="font-display text-lg font-bold"
                                            style={{ color: 'var(--accent)' }}
                                        >
                                            {tier.price_per_k}
                                        </span>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                ) : (
                    <p
                        className="mb-8 rounded-xl p-4 italic"
                        style={{
                            color: 'var(--muted)',
                            background: 'var(--card)',
                            border: '1px dashed var(--border)',
                        }}
                    >
                        No pricing tiers set yet.
                    </p>
                )}

                <Link
                    href={`/coins/${coin.id}/order/`}
                    className="inline-flex items-center gap-2 rounded-xl px-8 py-3.5 font-display font-bold"
                    style={{
                        background: 'var(--accent)',
                        color: '#0a0e17',
                        boxShadow: '0 4px 20px rgba(0,230,138,0.25)',
                    }}
                >
                    <i className="fas fa-paper-plane text-xs" /> Submit to Admin →
                </Link>

                <div
                    className="mt-8 rounded-xl p-4 text-sm"
                    style={{
                        background: 'rgba(0,230,138,0.08)',
                        border: '1px solid var(--accent-dim)',
                        color: 'var(--muted)',
                    }}
                >
                    <strong style={{ color: 'var(--accent)' }}>
                        <i className="fas fa-lightbulb" /> Tip:
                    </strong>{' '}
                    Send your coins first, then submit the form with your proof screenshot for faster approval.
                </div>
            </div>
        </Layout>
    );
}
