import { Head, Link, router } from '@inertiajs/react';
import { useState } from 'react';

import Layout from '../../components/Layout';

interface Tier {
    id: number;
    min_amount: number;
    max_amount: number;
    min_k: string;
    max_k: string;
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
        <button type="button" onClick={copy} className={`copy-btn${copied ? ' copied' : ''}`}>
            <i className={`fas ${copied ? 'fa-check' : 'fa-copy'} text-xs`} /> {copied ? 'Copied!' : 'Copy'}
        </button>
    );
}

export { CopyButton };

/** `#` shortcut shared by the original order-search inputs: typing `#`
 * inserts the sample order id at the caret. */
export function hashShortcut(event: React.KeyboardEvent<HTMLInputElement>, setValue: (value: string) => void) {
    if (event.key !== '#') return;
    event.preventDefault();
    const input = event.currentTarget;
    const start = input.selectionStart ?? input.value.length;
    const end = input.selectionEnd ?? input.value.length;
    const sample = 'MIH-O16EM81GOI';
    setValue(input.value.substring(0, start) + sample + input.value.substring(end));
    requestAnimationFrame(() => {
        input.selectionStart = input.selectionEnd = start + sample.length;
    });
}

/** Source `coins/home.html`: header + track-order search, coin cards with
 * tier tags and copyable receiver accounts, selling guide. Markup and
 * classes are the template's own (see resources/css/app.css). */
export default function CoinsHome({ coins }: Props) {
    const [trackId, setTrackId] = useState('');

    return (
        <Layout>
            <Head title="Coin Store • Sell to Admin" />
            <div className="coins-home">
                <section className="coins-header fade-up">
                    <div className="flex flex-col justify-between gap-3 md:flex-row md:items-center">
                        <div>
                            <h1 className="mb-1 font-display text-2xl font-extrabold md:text-3xl">
                                Coin <span className="logo-text">Store</span>
                            </h1>
                            <p className="text-sm" style={{ color: 'var(--muted)' }}>
                                Submit your coins to admin for review &amp; secure payout
                            </p>
                        </div>
                        <a
                            href="#submit-guide"
                            className="inline-flex items-center gap-2 self-start rounded-lg px-4 py-2 text-sm font-semibold md:self-center"
                            style={{ background: 'transparent', border: '1px solid var(--border)', color: 'var(--fg)' }}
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
                            name="order_id"
                            value={trackId}
                            onChange={(e) => setTrackId(e.target.value)}
                            onKeyDown={(e) => hashShortcut(e, setTrackId)}
                            placeholder="Track your order (e.g. MIH-XXXXXXXXXX)"
                            style={{
                                flex: 1,
                                background: 'var(--surface-700)',
                                border: '1.5px solid var(--border)',
                                borderRadius: '10px',
                                color: 'var(--fg)',
                                fontSize: '0.85rem',
                                fontFamily: 'inherit',
                                padding: '0.55rem 0.85rem',
                                outline: 'none',
                            }}
                        />
                        <button
                            type="submit"
                            style={{
                                background: 'var(--accent)',
                                color: '#0a0e17',
                                border: 'none',
                                borderRadius: '10px',
                                padding: '0.55rem 1.25rem',
                                fontFamily: "'Outfit', sans-serif",
                                fontWeight: 700,
                                fontSize: '0.85rem',
                                cursor: 'pointer',
                                whiteSpace: 'nowrap',
                            }}
                        >
                            Track
                        </button>
                    </form>
                </section>

                {coins.length > 0 ? (
                    <div className="coins-grid">
                        {coins.map((coin) => (
                            <div key={coin.id} className="coin-card fade-up">
                                <Link href={`/coins/${coin.id}/`} style={{ textDecoration: 'none', color: 'inherit' }}>
                                    <div className="coin-icon">
                                        {coin.image_url ? (
                                            <img src={coin.image_url} alt={coin.name} />
                                        ) : (
                                            <i className="fas fa-coins" />
                                        )}
                                    </div>
                                    <div className="coin-name">{coin.name}</div>
                                    {coin.description && <div className="coin-desc">{coin.description}</div>}
                                    {coin.tiers.length > 0 && (
                                        <div className="tier-preview">
                                            {coin.tiers.map((tier) => (
                                                <span key={tier.id} className="tier-tag">
                                                    {tier.display_range} @ {tier.price_per_k}/K
                                                </span>
                                            ))}
                                        </div>
                                    )}
                                </Link>

                                {coin.receiver_accounts.length > 0 && (
                                    <div className="card-receivers">
                                        <div className="card-receivers-label">
                                            <i
                                                className="fas fa-user-check text-xs"
                                                style={{ color: 'var(--accent)', marginRight: '0.3rem' }}
                                            />
                                            Send coins to
                                        </div>
                                        {coin.receiver_accounts.map((account) => (
                                            <div key={account.id} className="card-receiver-row">
                                                <div>
                                                    <div className="card-receiver-name">{account.username}</div>
                                                    {account.note && (
                                                        <div className="card-receiver-note">{account.note}</div>
                                                    )}
                                                </div>
                                                <CopyButton username={account.username} />
                                            </div>
                                        ))}
                                    </div>
                                )}

                                <Link href={`/coins/${coin.id}/`} className="card-cta">
                                    Submit to Admin <i className="fas fa-arrow-right text-xs" />
                                </Link>
                            </div>
                        ))}
                    </div>
                ) : (
                    <div className="empty-state">
                        <div className="empty-icon">
                            <i className="fas fa-envelope-open" />
                        </div>
                        <h2 className="mb-2 font-display text-xl font-semibold">No coins available</h2>
                        <p className="text-sm">Check back soon for available coins to submit.</p>
                    </div>
                )}

                <section
                    id="submit-guide"
                    className="fade-up mt-8 rounded-xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <h3 className="mb-3 font-display font-semibold">
                        <i
                            className="fas fa-list-check text-xs"
                            style={{ color: 'var(--accent)', marginRight: '0.4rem' }}
                        />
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
