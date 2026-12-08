import { Link, router, usePage } from '@inertiajs/react';
import { useEffect, useMemo, useRef, useState } from 'react';

import Layout from '../../components/Layout';
import type { CoinView } from './Home';

interface SavedMethod {
    id: number;
    global_method_id: number;
    account_number: string;
    display_name: string;
}

interface Profile {
    telegram_id: number;
    username: string;
    first_name: string;
    last_name: string;
}

interface Props {
    coin: CoinView;
    saved_methods: SavedMethod[];
    profile: Profile | null;
}

const REJECTED_KEY = 'rejectedScreenshotHashes';

function loadRejected(): Set<string> {
    try {
        return new Set(JSON.parse(sessionStorage.getItem(REJECTED_KEY) || '[]') as string[]);
    } catch {
        return new Set();
    }
}

async function hashFile(file: File): Promise<string> {
    const buffer = await file.arrayBuffer();
    const digest = await crypto.subtle.digest('SHA-256', buffer);
    return Array.from(new Uint8Array(digest))
        .map((b) => b.toString(16).padStart(2, '0'))
        .join('');
}

function formatK(raw: number): string {
    const num = raw / 1000;
    return num % 1 === 0 ? `${num}K` : `${num.toFixed(2)}K`;
}

/** Source `coins/order_form.html` incl. its client-side price calc,
 * duplicate-screenshot guard and submit checklist. */
export default function OrderForm({ coin, saved_methods, profile }: Props) {
    const page = usePage();
    const flashError = (page.flash as { error?: string } | undefined)?.error;

    const [amountK, setAmountK] = useState('');
    const [senderToken, setSenderToken] = useState('');
    const [manualUsername, setManualUsername] = useState('');
    const [selected, setSelected] = useState<Set<number>>(new Set());
    const [file, setFile] = useState<File | null>(null);
    const [preview, setPreview] = useState<string | null>(null);
    const [duplicate, setDuplicate] = useState(false);
    const [submitting, setSubmitting] = useState(false);
    const rejected = useRef<Set<string>>(loadRejected());
    const fileInput = useRef<HTMLInputElement>(null);

    const price = useMemo(() => {
        const kValue = parseFloat(amountK) || 0;
        const rawAmount = Math.round(kValue * 1000);
        if (kValue <= 0) return null;
        for (const tier of coin.tiers) {
            if (rawAmount >= tier.min_amount && rawAmount <= tier.max_amount) {
                return {
                    total: (rawAmount / 1000) * tier.price_per_k_value,
                    label: `Tier: ${formatK(tier.min_amount)}–${formatK(tier.max_amount)} @ ${tier.price_per_k}/K`,
                };
            }
        }
        return null;
    }, [amountK, coin.tiers]);

    const outOfRange = amountK !== '' && parseFloat(amountK) > 0 && price === null;

    const handleFile = async (chosen: File | null) => {
        setFile(chosen);
        setDuplicate(false);
        if (!chosen) {
            setPreview(null);
            return;
        }
        setPreview(URL.createObjectURL(chosen));
        try {
            const hash = await hashFile(chosen);
            setDuplicate(rejected.current.has(hash));
        } catch {
            // crypto.subtle unavailable — the server catches duplicates.
        }
    };

    const ready = price !== null && selected.size > 0 && file !== null && !duplicate;

    useEffect(() => {
        if (!ready) setSubmitting(false);
    }, [ready]);

    const submit = async (e: React.FormEvent) => {
        e.preventDefault();
        if (!ready || !price || !file || submitting) return;

        try {
            const hash = await hashFile(file);
            if (rejected.current.has(hash)) {
                setDuplicate(true);
                return;
            }
            rejected.current.add(hash);
            sessionStorage.setItem(REJECTED_KEY, JSON.stringify([...rejected.current]));
        } catch {
            // Server will catch duplicates.
        }

        const paymentData = saved_methods
            .filter((m) => selected.has(m.id))
            .map((m) => ({
                saved_method_id: m.id,
                account_number: m.account_number,
                amount: price.total,
            }));

        const data = new FormData();
        data.append('coin_amount', amountK);
        data.append('total_amount', price.total.toFixed(2));
        data.append('payment_data', JSON.stringify(paymentData));
        if (coin.require_sender_token) data.append('sender_token', senderToken);
        if (!profile) data.append('telegram_username', manualUsername);
        data.append('screenshot', file);

        setSubmitting(true);
        router.post(`/coins/${coin.id}/order/submit/`, data, {
            forceFormData: true,
            onFinish: () => setSubmitting(false),
        });
    };

    const reqRow = (done: boolean, text: string) => (
        <div
            className="flex items-center gap-2 py-1 text-sm"
            style={{ color: done ? 'var(--accent)' : 'var(--muted)' }}
        >
            <span className="w-[18px] text-center text-xs">
                <i className={`fas ${done ? 'fa-check-circle' : 'fa-circle'}`} />
            </span>
            <span>{text}</span>
        </div>
    );

    const inputStyle: React.CSSProperties = {
        width: '100%',
        background: '#151d2e',
        border: '1.5px solid var(--border)',
        borderRadius: '10px',
        color: 'var(--fg)',
        fontSize: '0.95rem',
        padding: '0.75rem 0.9rem',
        outline: 'none',
    };
    const labelStyle: React.CSSProperties = {
        display: 'block',
        fontSize: '0.8rem',
        fontWeight: 600,
        color: 'var(--muted)',
        marginBottom: '0.4rem',
        letterSpacing: '0.3px',
        textTransform: 'uppercase',
    };
    const cardStyle: React.CSSProperties = {
        background: 'var(--card)',
        border: '1px solid var(--border)',
        borderRadius: '16px',
        padding: '1.5rem',
        marginBottom: '1rem',
    };
    const cardTitle = (icon: string, text: string) => (
        <div
            className="mb-4 flex items-center gap-2 font-display text-base font-bold"
            style={{ color: 'var(--accent)' }}
        >
            <i className={`${icon} text-xs`} /> {text}
        </div>
    );

    return (
        <Layout>
            <div className="mx-auto max-w-[620px] py-8">
                <Link
                    href={`/coins/${coin.id}/`}
                    className="inline-flex items-center gap-2 py-4 pb-6 text-sm"
                    style={{ color: 'var(--muted)' }}
                >
                    <i className="fas fa-arrow-left text-xs" /> Back to {coin.name}
                </Link>

                <div className="mb-8 text-center">
                    <h1 className="mb-1 font-display text-3xl font-extrabold">
                        Submit <span style={{ color: 'var(--accent)' }}>{coin.name}</span>
                    </h1>
                    <p className="text-sm" style={{ color: 'var(--muted)' }}>
                        Fill in the details below to submit to admin for review
                    </p>
                </div>

                {flashError && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(239,68,68,0.1)',
                            border: '1px solid rgba(239,68,68,0.3)',
                            color: '#fca5a5',
                        }}
                    >
                        {flashError}
                    </div>
                )}

                <form onSubmit={submit}>
                    <div style={cardStyle}>
                        {cardTitle('fas fa-user-check', 'Your Telegram Account')}
                        {profile ? (
                            <div className="flex items-center gap-3 py-2">
                                <div
                                    className="flex h-11 w-11 items-center justify-center rounded-full text-lg font-bold"
                                    style={{ background: 'var(--accent)', color: 'var(--bg, #0a0e17)' }}
                                >
                                    {profile.first_name?.[0] ?? '?'}
                                </div>
                                <div>
                                    <div className="font-semibold">
                                        {profile.first_name}
                                        {profile.last_name ? ` ${profile.last_name}` : ''}
                                    </div>
                                    <div className="text-sm" style={{ color: 'var(--muted)' }}>
                                        {profile.username ? `@${profile.username}` : `tg:${profile.telegram_id}`}
                                    </div>
                                </div>
                            </div>
                        ) : (
                            <div>
                                <label style={labelStyle}>Telegram Username</label>
                                <input
                                    type="text"
                                    value={manualUsername}
                                    onChange={(e) => setManualUsername(e.target.value)}
                                    placeholder="@yourusername"
                                    required
                                    style={inputStyle}
                                />
                                <div className="mt-1 text-xs" style={{ color: 'var(--muted)' }}>
                                    Without @ is fine too
                                </div>
                            </div>
                        )}

                        {coin.require_sender_token && (
                            <div className="mt-4">
                                <label style={labelStyle}>
                                    {coin.sender_token_label}
                                    <span
                                        className="ml-1.5 rounded-full px-2 py-0.5 align-middle text-[0.65rem] font-bold tracking-wide uppercase"
                                        style={{ background: 'rgba(109,40,217,0.15)', color: '#a78bfa' }}
                                    >
                                        Required
                                    </span>
                                </label>
                                <div className="relative">
                                    <i
                                        className="fas fa-tag absolute top-1/2 left-3.5 -translate-y-1/2 text-sm"
                                        style={{ color: '#7c3aed' }}
                                    />
                                    <input
                                        type="text"
                                        value={senderToken}
                                        onChange={(e) => setSenderToken(e.target.value)}
                                        placeholder={`Enter your ${coin.sender_token_label.toLowerCase()}`}
                                        required
                                        style={{ ...inputStyle, paddingLeft: '2.5rem' }}
                                    />
                                </div>
                                <div className="mt-1 text-xs" style={{ color: 'var(--muted)' }}>
                                    Provided by admin or your referral partner
                                </div>
                            </div>
                        )}
                    </div>

                    <div style={cardStyle}>
                        {cardTitle('fas fa-coins', 'Coin Amount')}
                        <label style={labelStyle}>How many K (thousands) of coins are you submitting?</label>
                        <input
                            type="number"
                            step="0.01"
                            min="0.01"
                            value={amountK}
                            onChange={(e) => setAmountK(e.target.value)}
                            placeholder="e.g. 5.5"
                            required
                            style={inputStyle}
                        />
                        <div className="mt-1 text-xs" style={{ color: 'var(--muted)' }}>
                            1 K = 1000 coins. Example: 5.5 = 5,500 coins
                        </div>
                        {price && (
                            <div
                                className="mt-4 flex items-center justify-between rounded-xl px-5 py-4"
                                style={{ background: 'var(--accent-dim)', border: '1.5px solid var(--accent)' }}
                            >
                                <div>
                                    <div className="text-sm font-semibold" style={{ color: 'var(--muted)' }}>
                                        Estimated Payout
                                    </div>
                                    <div className="mt-0.5 text-xs" style={{ color: 'var(--muted)' }}>
                                        {price.label}
                                    </div>
                                </div>
                                <div
                                    className="font-display text-2xl font-extrabold"
                                    style={{ color: 'var(--accent)' }}
                                >
                                    {price.total.toFixed(2)}
                                </div>
                            </div>
                        )}
                        {outOfRange && (
                            <div className="mt-2 text-sm" style={{ color: '#ef4444' }}>
                                Amount is outside available price tiers.
                            </div>
                        )}
                    </div>

                    <div style={cardStyle}>
                        {cardTitle('fas fa-wallet', 'Payment Methods')}
                        <p className="mb-4 text-sm" style={{ color: 'var(--muted)' }}>
                            Select which payment methods to receive money on. <strong>Save your numbers</strong> in{' '}
                            <Link href="/payments/settings/" style={{ color: 'var(--accent)' }}>
                                Payment Settings
                            </Link>{' '}
                            first.
                        </p>
                        {saved_methods.length === 0 ? (
                            <div className="text-sm" style={{ color: 'var(--muted)' }}>
                                No saved payment methods.{' '}
                                <Link href="/payments/settings/" style={{ color: 'var(--accent)' }}>
                                    Add one in Settings
                                </Link>
                                .
                            </div>
                        ) : (
                            <div className="flex flex-col gap-3">
                                {saved_methods.map((method) => (
                                    <label
                                        key={method.id}
                                        className="flex cursor-pointer items-center gap-2 rounded-[10px] px-4 py-3 text-sm"
                                        style={{ background: '#0a0e17', border: '1px solid var(--border)' }}
                                    >
                                        <input
                                            type="checkbox"
                                            checked={selected.has(method.id)}
                                            onChange={(e) => {
                                                setSelected((prev) => {
                                                    const next = new Set(prev);
                                                    if (e.target.checked) next.add(method.id);
                                                    else next.delete(method.id);
                                                    return next;
                                                });
                                            }}
                                            style={{ accentColor: 'var(--accent)', width: '1rem', height: '1rem' }}
                                        />
                                        <span className="flex-1 font-semibold">{method.display_name}</span>
                                        <code
                                            className="rounded-md px-2.5 py-1 text-xs"
                                            style={{ background: '#151d2e', color: 'var(--muted)' }}
                                        >
                                            {method.account_number}
                                        </code>
                                    </label>
                                ))}
                            </div>
                        )}
                    </div>

                    <div style={cardStyle}>
                        {cardTitle('fas fa-image', 'Proof Screenshot')}
                        <div
                            className="relative cursor-pointer rounded-xl px-5 py-8 text-center"
                            style={{ border: '2px dashed var(--border)' }}
                            onClick={() => fileInput.current?.click()}
                            onDragOver={(e) => e.preventDefault()}
                            onDrop={(e) => {
                                e.preventDefault();
                                void handleFile(e.dataTransfer.files[0] ?? null);
                            }}
                        >
                            <input
                                ref={fileInput}
                                type="file"
                                accept="image/*"
                                className="hidden"
                                onChange={(e) => void handleFile(e.target.files?.[0] ?? null)}
                            />
                            <div className="mb-2.5 text-4xl" style={{ color: 'var(--accent)' }}>
                                <i className="fas fa-cloud-upload-alt" />
                            </div>
                            <div className="text-sm" style={{ color: 'var(--muted)' }}>
                                <strong style={{ color: 'var(--fg)' }}>Click or drag &amp; drop</strong> your proof
                                screenshot
                            </div>
                        </div>
                        {preview && (
                            <img
                                src={preview}
                                alt="Screenshot preview"
                                className="mt-4 w-full rounded-[10px]"
                                style={{ border: '1px solid var(--border)' }}
                            />
                        )}
                        {duplicate && (
                            <div
                                className="mt-3 rounded-[10px] px-4 py-3 text-sm"
                                style={{
                                    background: 'rgba(239,68,68,0.1)',
                                    border: '1px solid rgba(239,68,68,0.3)',
                                    color: '#fca5a5',
                                }}
                            >
                                <i className="fas fa-triangle-exclamation" />{' '}
                                <strong>This screenshot was already submitted.</strong> Please use a new screenshot.
                            </div>
                        )}
                    </div>

                    <button
                        type="submit"
                        disabled={!ready || submitting}
                        className="mt-2 inline-flex w-full items-center justify-center gap-2 rounded-xl px-4 py-4 font-display text-lg font-extrabold"
                        style={{
                            background: 'var(--accent)',
                            color: '#0a0e17',
                            boxShadow: '0 4px 20px rgba(0,230,138,0.25)',
                            opacity: !ready || submitting ? 0.5 : 1,
                            cursor: !ready || submitting ? 'not-allowed' : 'pointer',
                        }}
                    >
                        {submitting ? (
                            <>
                                <i className="fas fa-spinner fa-spin text-xs" /> Submitting…
                            </>
                        ) : (
                            <>
                                <i className="fas fa-paper-plane text-xs" /> Submit to Admin
                            </>
                        )}
                    </button>

                    <div
                        className="mt-4 rounded-[10px] px-4 py-3"
                        style={{ background: 'rgba(255,255,255,0.02)', border: '1px solid var(--border)' }}
                    >
                        <p
                            className="mb-2 text-xs font-bold tracking-wider uppercase"
                            style={{ color: 'var(--muted)' }}
                        >
                            <i className="fas fa-tasks" /> Complete to submit
                        </p>
                        {reqRow(price !== null, 'Enter coin amount within a tier')}
                        {reqRow(selected.size > 0, 'Select a payment method')}
                        {reqRow(file !== null, 'Upload proof screenshot')}
                        {reqRow(!duplicate, 'Use a new screenshot (not a duplicate)')}
                    </div>
                </form>

                <div
                    className="mt-6 rounded-xl p-4 text-sm"
                    style={{
                        background: 'rgba(0,230,138,0.08)',
                        border: '1px solid var(--accent-dim)',
                        color: 'var(--muted)',
                    }}
                >
                    <strong style={{ color: 'var(--accent)' }}>
                        <i className="fas fa-lightbulb" /> Tip:
                    </strong>{' '}
                    Double-check your Telegram username and payout details. Admin will contact you there after review.
                </div>
            </div>
        </Layout>
    );
}
