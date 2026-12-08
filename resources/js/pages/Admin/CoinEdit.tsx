import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface Tier {
    min_amount: number;
    max_amount: number;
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

const inputStyle: React.CSSProperties = {
    background: '#0a0e17',
    border: '1px solid var(--border)',
    color: 'var(--fg)',
};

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
        <Layout>
            <div className="mx-auto max-w-[680px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    {form.id ? 'Edit' : 'New'} <span style={{ color: 'var(--accent)' }}>Coin</span>
                </h1>
                <AdminNav current="/admin/coins/" />

                {flash?.error && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(239,68,68,0.1)',
                            border: '1px solid rgba(239,68,68,0.3)',
                            color: '#fca5a5',
                        }}
                    >
                        {flash.error}
                    </div>
                )}

                <div
                    className="flex flex-col gap-4 rounded-2xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <label className="text-sm font-semibold">
                        Name
                        <input
                            value={form.name}
                            onChange={(e) => set('name', e.target.value)}
                            className="mt-1.5 w-full rounded-[10px] px-3.5 py-2.5 text-sm outline-none"
                            style={inputStyle}
                        />
                    </label>
                    <label className="text-sm font-semibold">
                        Description
                        <textarea
                            value={form.description}
                            onChange={(e) => set('description', e.target.value)}
                            rows={3}
                            className="mt-1.5 w-full rounded-[10px] px-3.5 py-2.5 text-sm outline-none"
                            style={inputStyle}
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
                                className="w-20 rounded-lg px-2.5 py-1.5 outline-none"
                                style={inputStyle}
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
                    <label className="text-sm font-semibold">
                        Sender token label
                        <input
                            value={form.sender_token_label}
                            onChange={(e) => set('sender_token_label', e.target.value)}
                            className="mt-1.5 w-full rounded-[10px] px-3.5 py-2.5 text-sm outline-none"
                            style={inputStyle}
                        />
                    </label>

                    <div>
                        <div className="mb-2 flex items-center justify-between">
                            <span className="font-display font-bold">Price Tiers</span>
                            <button
                                type="button"
                                onClick={() =>
                                    set('tiers', [...form.tiers, { min_amount: 0, max_amount: 0, price_per_k: '0' }])
                                }
                                className="rounded-lg px-3 py-1 text-xs font-semibold"
                                style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                            >
                                + Add tier
                            </button>
                        </div>
                        {form.tiers.map((tier, i) => (
                            <div key={i} className="mb-2 flex items-center gap-2 text-sm">
                                <input
                                    type="number"
                                    value={tier.min_amount}
                                    placeholder="Min"
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) =>
                                                j === i ? { ...t, min_amount: Number(e.target.value) } : t,
                                            ),
                                        )
                                    }
                                    className="w-24 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                />
                                <span style={{ color: 'var(--muted)' }}>–</span>
                                <input
                                    type="number"
                                    value={tier.max_amount}
                                    placeholder="Max"
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) =>
                                                j === i ? { ...t, max_amount: Number(e.target.value) } : t,
                                            ),
                                        )
                                    }
                                    className="w-24 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                />
                                <span style={{ color: 'var(--muted)' }}>@</span>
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
                                    className="w-24 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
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
                                className="rounded-lg px-3 py-1 text-xs font-semibold"
                                style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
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
                                    className="flex-1 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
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
                                    className="flex-1 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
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
                        className="mt-2 rounded-[10px] py-2.5 font-display text-sm font-bold"
                        style={{ background: 'var(--accent)', color: '#0a0e17' }}
                    >
                        Save Coin
                    </button>
                </div>
            </div>
        </Layout>
    );
}
