import { Head, Link } from '@inertiajs/react';

import Layout from '../../components/Layout';
import type { CoinView } from './Home';
import { CopyButton } from './Home';

interface Props {
    coin: CoinView;
}

/** Source `coins/coin_detail.html` — markup and classes are the
 * template's own (see resources/css/app.css). */
export default function CoinDetail({ coin }: Props) {
    return (
        <Layout>
            <Head title={`${coin.name} • Sell to Admin`} />
            <div className="coin-detail-wrapper fade-up">
                <Link href="/coins/" className="back-link">
                    <i className="fas fa-arrow-left text-xs" /> Back to all coins
                </Link>

                <div className="coin-hero">
                    <div className="coin-icon">
                        {coin.image_url ? <img src={coin.image_url} alt={coin.name} /> : <i className="fas fa-coins" />}
                    </div>
                    <h1 className="coin-title">{coin.name}</h1>
                </div>

                {coin.description && <div className="coin-description">{coin.description}</div>}

                {coin.receiver_accounts.length > 0 && (
                    <>
                        <div className="section-title">
                            <i className="fas fa-user-check text-xs" style={{ color: 'var(--accent)' }} />
                            Send Your Coins To
                        </div>
                        <div className="receiver-card">
                            <p style={{ fontSize: '0.82rem', color: 'var(--muted)', marginBottom: '1rem' }}>
                                Send your coins to one of these admin accounts{' '}
                                <strong style={{ color: 'var(--fg)' }}>before submitting the form.</strong>
                            </p>
                            {coin.receiver_accounts.map((account) => (
                                <div key={account.id} className="receiver-row">
                                    <div>
                                        <div className="receiver-username">{account.username}</div>
                                        {account.note && <div className="receiver-note">{account.note}</div>}
                                    </div>
                                    <CopyButton username={account.username} />
                                </div>
                            ))}
                        </div>
                    </>
                )}

                <div className="section-title">
                    <i className="fas fa-chart-simple text-xs" style={{ color: 'var(--accent)' }} />
                    Pricing Tiers
                </div>

                {coin.tiers.length > 0 ? (
                    <table className="tiers-table">
                        <thead>
                            <tr>
                                <th>Amount Range</th>
                                <th>Price per 1,000 Coins</th>
                            </tr>
                        </thead>
                        <tbody>
                            {coin.tiers.map((tier) => (
                                <tr key={tier.id}>
                                    <td>{tier.display_range}</td>
                                    <td>
                                        <span className="price-val">{tier.price_per_k}</span>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                ) : (
                    <p className="no-tiers">No pricing tiers set yet.</p>
                )}

                <Link href={`/coins/${coin.id}/order/`} className="submit-cta">
                    <i className="fas fa-paper-plane text-xs" /> Submit to Admin →
                </Link>

                <div className="seller-note">
                    <strong>
                        <i className="fas fa-lightbulb" /> Tip:
                    </strong>{' '}
                    Send your coins first, then submit the form with your proof screenshot for faster approval.
                </div>
            </div>
        </Layout>
    );
}
