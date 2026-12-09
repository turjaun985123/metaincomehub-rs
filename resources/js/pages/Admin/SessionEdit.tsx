import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminLayout from '../../components/AdminLayout';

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
        <AdminLayout current="/admin/sessions/">
            <Head title="Admin · Session" />
            <div className="mx-auto max-w-[680px] py-8">
                <h1 className="adm-title">
                    {form.id ? 'Edit' : 'New'} <span>Session</span>
                </h1>
                {flash?.error && <div className="adm-error">{flash.error}</div>}
                <div className="adm-card flex flex-col gap-4">
                    <label style={{ fontSize: '0.9rem', fontWeight: 600 }}>
                        Title
                        <input
                            value={form.title}
                            onChange={(e) => set('title', e.target.value)}
                            className="adm-input"
                            style={{ marginTop: '0.4rem' }}
                        />
                    </label>
                    <label style={{ fontSize: '0.9rem', fontWeight: 600 }}>
                        Description
                        <textarea
                            value={form.description}
                            onChange={(e) => set('description', e.target.value)}
                            rows={2}
                            className="adm-input"
                            style={{ marginTop: '0.4rem' }}
                        />
                    </label>
                    <div className="flex flex-wrap gap-5 text-sm">
                        <label className="flex items-center gap-2">
                            Opens
                            <input
                                type="time"
                                value={form.open_time}
                                onChange={(e) => set('open_time', e.target.value)}
                                className="adm-input"
                                style={{ width: 'auto', padding: '0.4rem 0.6rem' }}
                            />
                        </label>
                        <label className="flex items-center gap-2">
                            Closes
                            <input
                                type="time"
                                value={form.close_time}
                                onChange={(e) => set('close_time', e.target.value)}
                                className="adm-input"
                                style={{ width: 'auto', padding: '0.4rem 0.6rem' }}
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
                                className="adm-btn"
                                style={{
                                    background: 'var(--accent-dim)',
                                    color: 'var(--accent)',
                                    padding: '0.3rem 0.8rem',
                                    fontSize: '0.78rem',
                                }}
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
                                    className="adm-input"
                                    style={{ width: '8.5rem', padding: '0.4rem 0.6rem' }}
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
                                    className="adm-select"
                                    style={{ width: 'auto', padding: '0.4rem 0.6rem' }}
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
                                    className="adm-input"
                                    style={{ width: '4.5rem', padding: '0.4rem 0.6rem' }}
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
                            Counts are whole OKs; the price per OK accepts up to 6 decimal places.
                        </p>
                        {form.tiers.map((tier, i) => (
                            <div key={i} className="mb-2 flex flex-wrap items-center gap-2 text-sm">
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
                                    className="adm-input"
                                    style={{ flex: '1 1 5.5rem', padding: '0.4rem 0.6rem' }}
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
                                    className="adm-input"
                                    style={{ flex: '1 1 5.5rem', padding: '0.4rem 0.6rem' }}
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
                                    className="adm-input"
                                    style={{ flex: '1 1 6.5rem', padding: '0.4rem 0.6rem' }}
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
                        className="adm-btn adm-btn-accent"
                        style={{ marginTop: '0.5rem' }}
                    >
                        Save Session
                    </button>
                </div>
            </div>
        </AdminLayout>
    );
}
