import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface Column {
    column_type: string;
    label: string;
    column_index: number;
    is_required: boolean;
    order: number;
}

interface Tier {
    min_count: number;
    max_count: number | null;
    price_per_ok: string;
}

interface SessionForm {
    id: number | null;
    title: string;
    description: string;
    open_time: string;
    close_time: string;
    is_active: boolean;
    columns: Column[];
    tiers: Tier[];
}

const inputStyle: React.CSSProperties = {
    background: '#0a0e17',
    border: '1px solid var(--border)',
    color: 'var(--fg)',
};

/** Admin session create/edit with column + pricing-tier inlines. */
export default function AdminSessionEdit({ session }: { session: SessionForm }) {
    const page = usePage();
    const flash = page.flash as { error?: string } | undefined;
    const [form, setForm] = useState<SessionForm>(session);
    const set = <K extends keyof SessionForm>(key: K, value: SessionForm[K]) =>
        setForm((f) => ({ ...f, [key]: value }));

    const save = () => {
        const data = {
            title: form.title,
            description: form.description,
            open_time: form.open_time,
            close_time: form.close_time,
            is_active: form.is_active ? 'true' : 'false',
            columns_json: JSON.stringify(form.columns),
            tiers_json: JSON.stringify(form.tiers),
        };
        if (form.id) {
            router.post(`/admin/sessions/${form.id}/edit/`, data);
        } else {
            router.post('/admin/sessions/new/', data);
        }
    };

    return (
        <Layout>
            <div className="mx-auto max-w-[680px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    {form.id ? 'Edit' : 'New'} <span style={{ color: 'var(--accent)' }}>Session</span>
                </h1>
                <AdminNav current="/admin/sessions/" />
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
                        Title
                        <input
                            value={form.title}
                            onChange={(e) => set('title', e.target.value)}
                            className="mt-1.5 w-full rounded-[10px] px-3.5 py-2.5 text-sm outline-none"
                            style={inputStyle}
                        />
                    </label>
                    <label className="text-sm font-semibold">
                        Description
                        <textarea
                            value={form.description}
                            onChange={(e) => set('description', e.target.value)}
                            rows={2}
                            className="mt-1.5 w-full rounded-[10px] px-3.5 py-2.5 text-sm outline-none"
                            style={inputStyle}
                        />
                    </label>
                    <div className="flex flex-wrap gap-5 text-sm">
                        <label className="flex items-center gap-2">
                            Opens
                            <input
                                type="time"
                                value={form.open_time}
                                onChange={(e) => set('open_time', e.target.value)}
                                className="rounded-lg px-2.5 py-1.5 outline-none"
                                style={inputStyle}
                            />
                        </label>
                        <label className="flex items-center gap-2">
                            Closes
                            <input
                                type="time"
                                value={form.close_time}
                                onChange={(e) => set('close_time', e.target.value)}
                                className="rounded-lg px-2.5 py-1.5 outline-none"
                                style={inputStyle}
                            />
                        </label>
                        <label className="flex items-center gap-2">
                            <input
                                type="checkbox"
                                checked={form.is_active}
                                onChange={(e) => set('is_active', e.target.checked)}
                            />{' '}
                            Active
                        </label>
                    </div>

                    <div>
                        <div className="mb-2 flex items-center justify-between">
                            <span className="font-display font-bold">Excel Columns</span>
                            <button
                                type="button"
                                onClick={() =>
                                    set('columns', [
                                        ...form.columns,
                                        {
                                            column_type: 'text',
                                            label: '',
                                            column_index: form.columns.length,
                                            is_required: false,
                                            order: form.columns.length,
                                        },
                                    ])
                                }
                                className="rounded-lg px-3 py-1 text-xs font-semibold"
                                style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                            >
                                + Add column
                            </button>
                        </div>
                        {form.columns.map((col, i) => (
                            <div key={i} className="mb-2 flex flex-wrap items-center gap-2 text-sm">
                                <input
                                    value={col.label}
                                    placeholder="Label"
                                    onChange={(e) =>
                                        set(
                                            'columns',
                                            form.columns.map((c, j) => (j === i ? { ...c, label: e.target.value } : c)),
                                        )
                                    }
                                    className="w-32 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                />
                                <select
                                    value={col.column_type}
                                    onChange={(e) =>
                                        set(
                                            'columns',
                                            form.columns.map((c, j) =>
                                                j === i ? { ...c, column_type: e.target.value } : c,
                                            ),
                                        )
                                    }
                                    className="rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                >
                                    <option value="username">username</option>
                                    <option value="text">text</option>
                                    <option value="number">number</option>
                                    <option value="link">link</option>
                                </select>
                                <input
                                    type="number"
                                    value={col.column_index}
                                    title="Column index"
                                    onChange={(e) =>
                                        set(
                                            'columns',
                                            form.columns.map((c, j) =>
                                                j === i ? { ...c, column_index: Number(e.target.value) } : c,
                                            ),
                                        )
                                    }
                                    className="w-16 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                />
                                <label className="flex items-center gap-1.5 text-xs">
                                    <input
                                        type="checkbox"
                                        checked={col.is_required}
                                        onChange={(e) =>
                                            set(
                                                'columns',
                                                form.columns.map((c, j) =>
                                                    j === i ? { ...c, is_required: e.target.checked } : c,
                                                ),
                                            )
                                        }
                                    />{' '}
                                    Required
                                </label>
                                <button
                                    type="button"
                                    onClick={() =>
                                        set(
                                            'columns',
                                            form.columns.filter((_, j) => j !== i),
                                        )
                                    }
                                    style={{ color: '#f87171' }}
                                >
                                    <i className="fas fa-trash" />
                                </button>
                            </div>
                        ))}
                    </div>

                    <div>
                        <div className="mb-2 flex items-center justify-between">
                            <span className="font-display font-bold">Pricing Tiers (per OK)</span>
                            <button
                                type="button"
                                onClick={() =>
                                    set('tiers', [...form.tiers, { min_count: 0, max_count: null, price_per_ok: '0' }])
                                }
                                className="rounded-lg px-3 py-1 text-xs font-semibold"
                                style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                            >
                                + Add tier
                            </button>
                        </div>
                        {form.tiers.map((tier, i) => (
                            <div key={i} className="mb-2 flex items-center gap-2 text-sm">
                                <span style={{ color: 'var(--muted)' }}>From</span>
                                <input
                                    type="number"
                                    value={tier.min_count}
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) =>
                                                j === i ? { ...t, min_count: Number(e.target.value) } : t,
                                            ),
                                        )
                                    }
                                    className="w-20 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                />
                                <span style={{ color: 'var(--muted)' }}>to</span>
                                <input
                                    type="number"
                                    value={tier.max_count ?? ''}
                                    placeholder="∞"
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) =>
                                                j === i
                                                    ? {
                                                          ...t,
                                                          max_count:
                                                              e.target.value === '' ? null : Number(e.target.value),
                                                      }
                                                    : t,
                                            ),
                                        )
                                    }
                                    className="w-20 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                />
                                <span style={{ color: 'var(--muted)' }}>@ ৳</span>
                                <input
                                    value={tier.price_per_ok}
                                    onChange={(e) =>
                                        set(
                                            'tiers',
                                            form.tiers.map((t, j) =>
                                                j === i ? { ...t, price_per_ok: e.target.value } : t,
                                            ),
                                        )
                                    }
                                    className="w-24 rounded-lg px-2.5 py-1.5 outline-none"
                                    style={inputStyle}
                                />
                                <button
                                    type="button"
                                    onClick={() =>
                                        set(
                                            'tiers',
                                            form.tiers.filter((_, j) => j !== i),
                                        )
                                    }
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
                        Save Session
                    </button>
                </div>
            </div>
        </Layout>
    );
}
