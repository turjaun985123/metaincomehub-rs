import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminLayout from '../../components/AdminLayout';

interface Tier {
    /** Bounds are entered in K as decimal strings (up to 6dp) so no
     * precision is lost passing through a JS number. */
    min_k: string;
    max_k: string;
    price_per_k: string;
}

interface Receiver {
    username: string;
    note: string;
}

interface CoinForm {
    id: number | null;
    name: string;
    description: string;
    is_active: boolean;
    order: number;
    require_sender_token: boolean;
    sender_token_label: string;
    tiers: Tier[];
    receivers: Receiver[];
}

/** Admin coin create/edit with price-tier + receiver inlines. */
export default function AdminCoinEdit({ coin }: { coin: CoinForm }) {
    const page = usePage();
    const flash = page.flash as { error?: string } | undefined;
    const [form, setForm] = useState<CoinForm>(coin);
    const set = <K extends keyof CoinForm>(key: K, value: CoinForm[K]) => setForm((f) => ({ ...f, [key]: value }));

    const save = () => {
        const data = {
            name: form.name,
            description: form.description,
            is_active: form.is_active ? 'true' : 'false',
            order: String(form.order),
            require_sender_token: form.require_sender_token ? 'true' : 'false',
            sender_token_label: form.sender_token_label,
            tiers_json: JSON.stringify(form.tiers),
            receivers_json: JSON.stringify(form.receivers),
        };
        if (form.id) {
            router.post(`/admin/coins/${form.id}/edit/`, data);
        } else {
            router.post('/admin/coins/new/', data);
        }
    };

    return (
        <AdminLayout current="/admin/coins/">
            <Head title="Admin · Coin" />
            <div className="mx-auto max-w-[680px] py-8">
                <h1 className="adm-title">
                    {form.id ? 'Edit' : 'New'} <span>Coin</span>
                </h1>

                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <div className="adm-card flex flex-col gap-4">
                    <label style={{ fontSize: '0.9rem', fontWeight: 600 }}>
                        Name
                        <input
                            value={form.name}
                            onChange={(e) => set('name', e.target.value)}
                            className="adm-input"
                            style={{ marginTop: '0.4rem' }}
                        />
                    </label>
                    <label style={{ fontSize: '0.9rem', fontWeight: 600 }}>
                        Description
                        <textarea
                            value={form.description}
                            onChange={(e) => set('description', e.target.value)}
                            rows={3}
                            className="adm-input"
                            style={{ marginTop: '0.4rem' }}
                        />
                    </label>
                    <div className="flex flex-wrap gap-5 text-sm">
                        <label className="flex items-center gap-2">
                            <input
                                type="checkbox"
                                checked={form.is_active}
                                onChange={(e) => set('is_active', e.target.checked)}
                            />{' '}
                            Active
                        </label>
                        <label className="flex items-center gap-2">
                            Order
                            <input
                                type="number"
                                value={form.order}
                                onChange={(e) => set('order', Number(e.target.value))}
                                className="adm-input"
                                style={{ width: '5.5rem', padding: '0.4rem 0.6rem' }}
                            />
                        </label>
                        <label className="flex items-center gap-2">
                            <input
                                type="checkbox"
                                checked={form.require_sender_token}
                                onChange={(e) => set('require_sender_token', e.target.checked)}
                            />{' '}
                            Require sender token
                        </label>
                    </div>
                    <label style={{ fontSize: '0.9rem', fontWeight: 600 }}>
                        Sender token label
                        <input
                            value={form.sender_token_label}
                            onChange={(e) => set('sender_token_label', e.target.value)}
                            className="adm-input"
                            style={{ marginTop: '0.4rem' }}
                        />
                    </label>

                    <div>
                        <div className="mb-2 flex items-center justify-between">
                            <span className="font-display font-bold">Price Tiers</span>
                            <button
                                type="button"
                                onClick={() =>
                                    set('tiers', [...form.tiers, { min_k: '1', max_k: '', price_per_k: '' }])
                                }
                                className="adm-btn"
                                style={{
                                    background: 'var(--accent-dim)',
                                    color: 'var(--accent)',
                                    padding: '0.3rem 0.8rem',
                                    fontSize: '0.78rem',
                                }}
                            >
                                + Add tier
                            </button>
                        </div>
                        <p className="mb-2 text-xs" style={{ color: 'var(--muted)' }}>
                            Amounts are in K (1K = 1000 coins), up to 6 decimal places. New tiers start at 1K by
                            default; a tier may start below 1K.
                        </p>
                        {form.tiers.map((tier, i) => (
                            <div key={i} className="mb-2 flex flex-wrap items-center gap-2 text-sm">
                                <input
                                    type="text"
                                    inputMode="decimal"
                                    value={tier.min_k}
                                    placeholder="Start"
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) => (j === i ? { ...t, min_k: e.target.value } : t)),
                                        )
                                    }
                                    className="adm-input"
                                    style={{ flex: '1 1 6.5rem', padding: '0.4rem 0.6rem' }}
                                />
                                <span style={{ color: 'var(--muted)' }}>K –</span>
                                <input
                                    type="text"
                                    inputMode="decimal"
                                    value={tier.max_k}
                                    placeholder="End"
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) => (j === i ? { ...t, max_k: e.target.value } : t)),
                                        )
                                    }
                                    className="adm-input"
                                    style={{ flex: '1 1 6.5rem', padding: '0.4rem 0.6rem' }}
                                />
                                <span style={{ color: 'var(--muted)' }}>K @</span>
                                <input
                                    value={tier.price_per_k}
                                    placeholder="Price / K"
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) =>
                                                j === i ? { ...t, price_per_k: e.target.value } : t,
                                            ),
                                        )
                                    }
                                    className="adm-input"
                                    style={{ flex: '1 1 6.5rem', padding: '0.4rem 0.6rem' }}
                                />
                                <span style={{ color: 'var(--muted)' }}>/K</span>
                                <button
                                    type="button"
                                    onClick={() =>
                                        set(
                                            'tiers',
                                            form.tiers.filter((_, j) => j !== i),
                                        )
                                    }
                                    className="text-sm"
                                    style={{ color: '#f87171' }}
                                >
                                    <i className="fas fa-trash" />
                                </button>
                            </div>
                        ))}
                    </div>

                    <div>
                        <div className="mb-2 flex items-center justify-between">
                            <span className="font-display font-bold">Receiver Accounts</span>
                            <button
                                type="button"
                                onClick={() => set('receivers', [...form.receivers, { username: '', note: '' }])}
                                className="adm-btn"
                                style={{
                                    background: 'var(--accent-dim)',
                                    color: 'var(--accent)',
                                    padding: '0.3rem 0.8rem',
                                    fontSize: '0.78rem',
                                }}
                            >
                                + Add receiver
                            </button>
                        </div>
                        {form.receivers.map((receiver, i) => (
                            <div key={i} className="mb-2 flex items-center gap-2 text-sm">
                                <input
                                    value={receiver.username}
                                    placeholder="Username"
                                    onChange={(e) =>
                                        set(
                                            'receivers',
                                            form.receivers.map((r, j) =>
                                                j === i ? { ...r, username: e.target.value } : r,
                                            ),
                                        )
                                    }
                                    className="adm-input"
                                    style={{ flex: 1, padding: '0.4rem 0.6rem' }}
                                />
                                <input
                                    value={receiver.note}
                                    placeholder="Note"
                                    onChange={(e) =>
                                        set(
                                            'receivers',
                                            form.receivers.map((r, j) =>
                                                j === i ? { ...r, note: e.target.value } : r,
                                            ),
                                        )
                                    }
                                    className="adm-input"
                                    style={{ flex: 1, padding: '0.4rem 0.6rem' }}
                                />
                                <button
                                    type="button"
                                    onClick={() =>
                                        set(
                                            'receivers',
                                            form.receivers.filter((_, j) => j !== i),
                                        )
                                    }
                                    className="text-sm"
                                    style={{ color: '#f87171' }}
                                >
                                    <i className="fas fa-trash" />
                                </button>
                            </div>
                        ))}
                    </div>

                    <button
                        type="button"
                        onClick={save}
                        className="adm-btn adm-btn-accent"
                        style={{ marginTop: '0.5rem' }}
                    >
                        Save Coin
                    </button>
                </div>
            </div>
        </AdminLayout>
    );
}
