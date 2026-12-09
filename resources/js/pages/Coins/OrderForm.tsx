import { Head, Link, router, usePage } from '@inertiajs/react';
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
 * duplicate-screenshot guard and submit checklist. Markup and classes
 * are the template's own (see resources/css/app.css). */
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
    const [dragOver, setDragOver] = useState(false);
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
        <div className={`req-row ${done ? 'req-done' : 'req-pending'}`}>
            <span className="req-icon">
                <i className={`fas ${done ? 'fa-check-circle' : 'fa-circle'}`} />
            </span>
            <span className="req-text">{text}</span>
        </div>
    );

    const cardTitle = (icon: string, text: string) => (
        <div className="card-title">
            <i className={`${icon} text-xs`} /> {text}
        </div>
    );

    const isDuplicateError = flashError?.includes('already been used');

    return (
        <Layout>
            <Head title={`Submit ${coin.name} • Sell to Admin`} />
            <div className="order-form-wrapper">
                <Link href={`/coins/${coin.id}/`} className="back-link">
                    <i className="fas fa-arrow-left text-xs" /> Back to {coin.name}
                </Link>

                <div className="form-header">
                    <h1>
                        Submit <span>{coin.name}</span>
                    </h1>
                    <p>Fill in the details below to submit to admin for review</p>
                </div>

                {flashError &&
                    (isDuplicateError ? (
                        <div className="duplicate-error">
                            <div className="dup-icon">
                                <i className="fas fa-ban" />
                            </div>
                            <div className="dup-text">
                                <strong>Duplicate Screenshot Detected</strong>
                                {flashError}
                            </div>
                        </div>
                    ) : (
                        <div className="error-msg">{flashError}</div>
                    ))}

                <form onSubmit={submit}>
                    <div className="form-card">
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
                            <div className="input-group">
                                <label>Telegram Username</label>
                                <input
                                    type="text"
                                    value={manualUsername}
                                    onChange={(e) => setManualUsername(e.target.value)}
                                    placeholder="@yourusername"
                                    required
                                />
                                <div className="input-hint">Without @ is fine too</div>
                            </div>
                        )}

                        {coin.require_sender_token && (
                            <div className="input-group" style={{ marginTop: '1rem' }}>
                                <label>
                                    {coin.sender_token_label}
                                    <span className="required-badge">Required</span>
                                </label>
                                <div className="token-input-wrap">
                                    <span className="token-icon">
                                        <i className="fas fa-tag" />
                                    </span>
                                    <input
                                        type="text"
                                        value={senderToken}
                                        onChange={(e) => setSenderToken(e.target.value)}
                                        placeholder={`Enter your ${coin.sender_token_label.toLowerCase()}`}
                                        required
                                    />
                                </div>
                                <div className="input-hint">Provided by admin or your referral partner</div>
                            </div>
                        )}
                    </div>

                    <div className="form-card">
                        {cardTitle('fas fa-coins', 'Coin Amount')}
                        <div className="input-group">
                            <label>How many K (thousands) of coins are you submitting?</label>
                            <input
                                type="number"
                                step="0.01"
                                min="0.01"
                                value={amountK}
                                onChange={(e) => setAmountK(e.target.value)}
                                placeholder="e.g. 5.5"
                                required
                            />
                            <div className="input-hint">1 K = 1000 coins. Example: 5.5 = 5,500 coins</div>
                        </div>
                        {price && (
                            <div className="price-display">
                                <div>
                                    <div className="price-label">Estimated Payout</div>
                                    <div className="price-tier">{price.label}</div>
                                </div>
                                <div className="price-value">{price.total.toFixed(2)}</div>
                            </div>
                        )}
                        {outOfRange && (
                            <div style={{ color: '#ef4444', fontSize: '0.85rem', marginTop: '0.5rem' }}>
                                Amount is outside available price tiers.
                            </div>
                        )}
                    </div>

                    <div className="form-card">
                        {cardTitle('fas fa-wallet', 'Payment Methods')}
                        <p style={{ color: 'var(--muted)', fontSize: '0.9rem', marginBottom: '1rem' }}>
                            Select which payment methods to receive money on. <strong>Save your numbers</strong> in{' '}
                            <Link href="/payments/settings/" style={{ color: 'var(--accent)' }}>
                                Payment Settings
                            </Link>{' '}
                            first.
                        </p>
                        {saved_methods.length === 0 ? (
                            <div style={{ color: 'var(--muted)', fontSize: '0.9rem' }}>
                                No saved payment methods.{' '}
                                <Link href="/payments/settings/" style={{ color: 'var(--accent)' }}>
                                    Add one in Settings
                                </Link>
                                .
                            </div>
                        ) : (
                            <div style={{ display: 'flex', flexDirection: 'column', gap: '0.5rem' }}>
                                {saved_methods.map((method) => (
                                    <label key={method.id} className="saved-method-row">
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
                                        />
                                        <span style={{ flex: 1, fontWeight: 600 }}>{method.display_name}</span>
                                        <code>{method.account_number}</code>
                                    </label>
                                ))}
                            </div>
                        )}
                    </div>

                    <div className="form-card">
                        {cardTitle('fas fa-image', 'Proof Screenshot')}
                        <div
                            className={`file-drop${dragOver ? ' over' : ''}`}
                            onClick={() => fileInput.current?.click()}
                            onDragOver={(e) => {
                                e.preventDefault();
                                setDragOver(true);
                            }}
                            onDragLeave={() => setDragOver(false)}
                            onDrop={(e) => {
                                e.preventDefault();
                                setDragOver(false);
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
                            <div className="file-drop-icon">
                                <i className="fas fa-cloud-upload-alt" />
                            </div>
                            <div className="file-drop-text">
                                <strong>Click or drag &amp; drop</strong> your proof screenshot
                            </div>
                        </div>
                        {preview && <img src={preview} alt="Screenshot preview" className="preview-img" />}
                        {duplicate && (
                            <div
                                style={{
                                    marginTop: '0.75rem',
                                    background: 'rgba(239,68,68,0.1)',
                                    border: '1px solid rgba(239,68,68,0.3)',
                                    borderRadius: '10px',
                                    padding: '0.75rem 1rem',
                                    color: '#fca5a5',
                                    fontSize: '0.85rem',
                                }}
                            >
                                <i className="fas fa-triangle-exclamation" />{' '}
                                <strong>This screenshot was already submitted.</strong> Please use a new screenshot.
                            </div>
                        )}
                    </div>

                    <button type="submit" disabled={!ready || submitting} className="submit-btn">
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

                    <div className="submit-reqs">
                        <p className="submit-reqs-title">
                            <i className="fas fa-tasks" /> Complete to submit
                        </p>
                        {reqRow(price !== null, 'Enter coin amount within a tier')}
                        {reqRow(selected.size > 0, 'Select a payment method')}
                        {reqRow(file !== null, 'Upload proof screenshot')}
                        {reqRow(!duplicate, 'Use a new screenshot (not a duplicate)')}
                    </div>
                </form>

                <div className="form-note">
                    <strong>
                        <i className="fas fa-lightbulb" /> Tip:
                    </strong>{' '}
                    Double-check your Telegram username and payout details. Admin will contact you there after review.
                </div>
            </div>
        </Layout>
    );
}
