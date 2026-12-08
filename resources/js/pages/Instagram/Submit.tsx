import { router } from '@inertiajs/react';
import { useRef, useState } from 'react';

import Layout from '../../components/Layout';

interface Column {
    id: number;
    label: string;
    column_type: string;
    is_required: boolean;
}

interface Method {
    id: number;
    global_method_id: number;
    name: string;
    account_number: string;
    disabled: boolean;
}

interface Props {
    session: { id: number; title: string; description: string; target_date: string };
    columns: Column[];
    methods: Method[];
    errors: string[];
    has_existing_payments: boolean;
}

/** Instagram work — Excel submission form (source submit.html). */
export default function InstagramSubmit({ session, columns, methods, errors, has_existing_payments }: Props) {
    const [idCount, setIdCount] = useState('');
    const [selected, setSelected] = useState<number[]>([]);
    const [busy, setBusy] = useState(false);
    const fileRef = useRef<HTMLInputElement>(null);

    const toggle = (id: number, disabled: boolean) => {
        if (disabled) return;
        setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
    };

    const submit = () => {
        const file = fileRef.current?.files?.[0];
        const data = new FormData();
        data.append('id_count', idCount);
        if (file) data.append('excel_file', file);
        data.append('saved_method_ids', JSON.stringify(selected));
        setBusy(true);
        router.post(`/instagram-work/submit/${session.id}/`, data, {
            forceFormData: true,
            onFinish: () => setBusy(false),
        });
    };

    return (
        <Layout>
            <div className="mx-auto max-w-[640px] py-8">
                <h1 className="mb-1 font-display text-2xl font-extrabold">{session.title}</h1>
                <p className="mb-6 text-sm" style={{ color: 'var(--muted)' }}>
                    Target date: <strong style={{ color: 'var(--fg)' }}>{session.target_date}</strong> · Upload your
                    Excel file with the columns below.
                </p>

                {errors.length > 0 && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(239,68,68,0.1)',
                            border: '1px solid rgba(239,68,68,0.3)',
                            color: '#fca5a5',
                            whiteSpace: 'pre-wrap',
                        }}
                    >
                        {errors.join('\n')}
                    </div>
                )}

                <div
                    className="mb-5 rounded-2xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <div className="mb-4">
                        <label className="mb-1.5 block text-sm font-semibold">ID Count</label>
                        <input
                            type="number"
                            min={1}
                            value={idCount}
                            onChange={(e) => setIdCount(e.target.value)}
                            placeholder="Number of IDs"
                            className="w-full rounded-[10px] px-4 py-2.5 text-sm outline-none"
                            style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                        />
                    </div>
                    <div className="mb-4">
                        <label className="mb-1.5 block text-sm font-semibold">Upload Excel File (.xlsx / .xls)</label>
                        <input
                            ref={fileRef}
                            type="file"
                            accept=".xlsx,.xls"
                            className="w-full rounded-[10px] px-4 py-2.5 text-sm"
                            style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                        />
                    </div>
                    {columns.length > 0 && (
                        <div className="text-xs" style={{ color: 'var(--muted)' }}>
                            Columns: {columns.map((c) => `${c.label}${c.is_required ? ' *' : ''}`).join(' · ')}
                        </div>
                    )}
                </div>

                {methods.length > 0 && (
                    <div
                        className="mb-5 rounded-2xl p-5"
                        style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                    >
                        <div className="mb-1 font-display font-bold">Payment Methods</div>
                        {has_existing_payments && (
                            <p className="mb-3 text-xs" style={{ color: 'var(--muted)' }}>
                                Methods already used today are disabled.
                            </p>
                        )}
                        <div className="flex flex-col gap-2">
                            {methods.map((m) => (
                                <label
                                    key={m.id}
                                    className="flex items-center gap-3 rounded-[10px] px-3 py-2 text-sm"
                                    style={{
                                        background: 'rgba(255,255,255,0.03)',
                                        opacity: m.disabled ? 0.45 : 1,
                                        cursor: m.disabled ? 'not-allowed' : 'pointer',
                                    }}
                                >
                                    <input
                                        type="checkbox"
                                        disabled={m.disabled}
                                        checked={selected.includes(m.id)}
                                        onChange={() => toggle(m.id, m.disabled)}
                                    />
                                    <span className="flex-1">
                                        {m.name} — {m.account_number}
                                    </span>
                                    {m.disabled && <span className="text-xs">Used today</span>}
                                </label>
                            ))}
                        </div>
                    </div>
                )}

                <button
                    type="button"
                    disabled={busy}
                    onClick={submit}
                    className="w-full rounded-[10px] py-3 font-display text-sm font-bold"
                    style={{ background: 'var(--accent)', color: '#0a0e17', opacity: busy ? 0.5 : 1 }}
                >
                    <i className="fas fa-upload mr-2" /> Submit File
                </button>
            </div>
        </Layout>
    );
}
