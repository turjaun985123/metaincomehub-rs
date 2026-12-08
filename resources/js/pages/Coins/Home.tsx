import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import Layout from '../../components/Layout';

interface Tier {
    id: number;
    min_amount: number;
    max_amount: number;
    price_per_k: string;
    price_per_k_value: number;
    display_range: string;
}

interface Receiver {
    id: number;
    username: string;
    note: string;
}

export interface CoinView {
    id: number;
    name: string;
    description: string;
    require_sender_token: boolean;
    sender_token_label: string;
    image_url: string | null;
    tiers: Tier[];
    receiver_accounts: Receiver[];
}

interface Props {
    coins: CoinView[];
}

function CopyButton({ username }: { username: string }) {
    const [copied, setCopied] = useState(false);
    const copy = async () => {
        try {
            await navigator.clipboard.writeText(username);
        } catch {
            const el = document.createElement('textarea');
            el.value = username;
            document.body.appendChild(el);
            el.select();
            document.execCommand('copy');
            document.body.removeChild(el);
        }
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
    };
    return (
        <button
            type="button"
            onClick={copy}
            className="shrink-0 rounded-md px-2.5 py-1 text-xs font-semibold"
            style={{
                background: 'var(--card)',
                border: '1px solid var(--border)',
                color: 'var(--accent)',
            }}
        >
            <i className={`fas ${copied ? 'fa-check' : 'fa-copy'} mr-1 text-xs`} />
            {copied ? 'Copied!' : 'Copy'}
        </button>
    );
}

export { CopyButton };

/** Source `coins/home.html`: header + track-order search, coin cards with
 * tier tags and copyable receiver accounts, selling guide. */
export default function CoinsHome({ coins }: Props) {
    const [trackId, setTrackId] = useState('');

    return (
        <Layout>
            <div className="py-6">
                <section
                    className="mb-8 rounded-[20px] p-6"
                    style={{
                        background: 'linear-gradient(135deg, rgba(0,230,138,0.08), rgba(0,191,110,0.04))',
                        border: '1px solid var(--border)',
                    }}
                >
                    <div className="flex flex-col justify-between gap-3 md:flex-row md:items-center">
                        <div>
                            <h1 className="mb-1 font-display text-2xl font-extrabold md:text-3xl">
                                Coin{' '}
                                <span
                                    style={{
                                        background: 'linear-gradient(135deg, #00e68a, #70ffc5)',
                                        WebkitBackgroundClip: 'text',
                                        WebkitTextFillColor: 'transparent',
                                        backgroundClip: 'text',
                                    }}
                                >
                                    Store
                                </span>
                            </h1>
                            <p className="text-sm" style={{ color: 'var(--muted)' }}>
                                Submit your coins to admin for review &amp; secure payout
                            </p>
                        </div>
                        <a
                            href="#submit-guide"
                            className="inline-flex items-center gap-2 self-start rounded-lg px-4 py-2 text-sm font-semibold md:self-center"
                            style={{ border: '1px solid var(--border)', color: 'var(--fg)' }}
                        >
                            <i className="fas fa-book text-xs" /> Selling Guide
                        </a>
                    </div>

                    <form
                        className="mt-4 flex items-center gap-2 pt-4"
                        style={{ borderTop: '1px solid var(--border)' }}
                        onSubmit={(e) => {
                            e.preventDefault();
                            router.get('/coins/search/', { order_id: trackId });
                        }}
                    >
                        <i className="fas fa-search text-sm" style={{ color: 'var(--muted)' }} />
                        <input
                            type="text"
                            value={trackId}
                            onChange={(e) => setTrackId(e.target.value)}
                            placeholder="Track your order (e.g. MIH-XXXXXXXXXX)"
                            className="flex-1 rounded-[10px] px-3.5 py-2 text-sm outline-none"
                            style={{
                                background: '#151d2e',
                                border: '1.5px solid var(--border)',
                                color: 'var(--fg)',
                            }}
                        />
                        <button
                            type="submit"
                            className="rounded-[10px] px-5 py-2 font-display text-sm font-bold whitespace-nowrap"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            Track
                        </button>
                    </form>
                </section>

                {coins.length > 0 ? (
                    <div className="grid grid-cols-1 gap-6 py-4 md:grid-cols-2 lg:grid-cols-3">
                        {coins.map((coin) => (
                            <div
                                key={coin.id}
                                className="relative block overflow-hidden rounded-2xl p-5"
                                style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                            >
                                <Link href={`/coins/${coin.id}/`} className="block" style={{ color: 'inherit' }}>
                                    {coin.image_url ? (
                                        <img
                                            src={coin.image_url}
                                            alt={coin.name}
                                            className="mb-4 h-12 w-12 rounded-xl object-cover"
                                            style={{ border: '1px solid var(--accent)' }}
                                        />
                                    ) : (
                                        <div
                                            className="mb-4 flex h-12 w-12 items-center justify-center rounded-xl text-2xl"
                                            style={{
                                                background: 'var(--accent-dim)',
                                                border: '1px solid var(--accent)',
                                                color: 'var(--accent)',
                                            }}
                                        >
                                            <i className="fas fa-coins" />
                                        </div>
                                    )}
                                    <div className="mb-2 font-display text-xl font-bold">{coin.name}</div>
                                    {coin.description && (
                                        <div
                                            className="mb-4 line-clamp-3 text-sm leading-relaxed"
                                            style={{ color: 'var(--muted)' }}
                                        >
                                            {coin.description}
                                        </div>
                                    )}
                                    {coin.tiers.length > 0 && (
                                        <div className="my-4 flex flex-wrap gap-2">
                                            {coin.tiers.map((tier) => (
                                                <span
                                                    key={tier.id}
                                                    className="rounded-full px-3 py-1 text-xs font-semibold"
                                                    style={{
                                                        background: 'var(--accent-dim)',
                                                        border: '1px solid var(--accent)',
                                                        color: 'var(--accent)',
                                                    }}
                                                >
                                                    {tier.display_range} @ {tier.price_per_k}/K
                                                </span>
                                            ))}
                                        </div>
                                    )}
                                </Link>

                                {coin.receiver_accounts.length > 0 && (
                                    <div className="mt-3 pt-3" style={{ borderTop: '1px solid var(--border)' }}>
                                        <div
                                            className="mb-2 text-[0.7rem] font-bold tracking-wider uppercase"
                                            style={{ color: 'var(--muted)' }}
                                        >
                                            <i
                                                className="fas fa-user-check mr-1 text-xs"
                                                style={{ color: 'var(--accent)' }}
                                            />
                                            Send coins to
                                        </div>
                                        {coin.receiver_accounts.map((account) => (
                                            <div
                                                key={account.id}
                                                className="mb-1.5 flex items-center justify-between gap-2 rounded-lg px-3 py-2"
                                                style={{
                                                    background: 'var(--accent-dim)',
                                                    border: '1px solid rgba(0,230,138,0.2)',
                                                }}
                                            >
                                                <div>
                                                    <div
                                                        className="font-display text-sm font-bold"
                                                        style={{ color: 'var(--accent)' }}
                                                    >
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
                                )}

                                <Link
                                    href={`/coins/${coin.id}/`}
                                    className="mt-4 inline-flex items-center gap-2 rounded-[10px] px-5 py-2.5 text-sm font-bold"
                                    style={{ background: 'var(--accent)', color: '#0a0e17' }}
                                >
                                    Submit to Admin <i className="fas fa-arrow-right text-xs" />
                                </Link>
                            </div>
                        ))}
                    </div>
                ) : (
                    <div className="py-12 text-center" style={{ color: 'var(--muted)' }}>
                        <div className="mb-4 text-4xl opacity-60">
                            <i className="fas fa-envelope-open" />
                        </div>
                        <h2 className="mb-2 font-display text-xl font-semibold" style={{ color: 'var(--fg)' }}>
                            No coins available
                        </h2>
                        <p className="text-sm">Check back soon for available coins to submit.</p>
                    </div>
                )}

                <section
                    id="submit-guide"
                    className="mt-8 rounded-xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <h3 className="mb-3 font-display font-semibold">
                        <i className="fas fa-list-check mr-1.5 text-xs" style={{ color: 'var(--accent)' }} />
                        How to Sell Coins to Admin
                    </h3>
                    <ul className="space-y-2 text-sm" style={{ color: 'var(--muted)' }}>
                        {[
                            'Select a coin from the list above',
                            'Copy the admin username and send your coins to them',
                            'Click "Submit to Admin" and fill in the form with proof',
                            'Admin reviews within 24h — get paid instantly on approval',
                        ].map((step) => (
                            <li key={step} className="flex items-start gap-2">
                                <i className="fas fa-check mt-0.5" style={{ color: 'var(--accent)' }} />
                                <span>{step}</span>
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </Layout>
    );
}
