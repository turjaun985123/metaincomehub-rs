import { useEffect, useState } from 'react';

import Layout from '../../components/Layout';

interface GlobalMethod {
    id: number;
    name: string;
}

interface SavedMethod {
    id: number;
    global_method_id: number;
    name: string;
    account_number: string;
    is_active: boolean;
}

interface Group {
    account_number: string;
    global_method_ids: number[];
}

interface Props {
    global_methods: GlobalMethod[];
    saved_methods: SavedMethod[];
    grouped: Group[];
}

function xsrfToken(): string {
    const match = document.cookie.match(/XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : '';
}

async function api(path: string, body?: unknown): Promise<Response> {
    return fetch(path, {
        method: body === undefined ? 'GET' : 'POST',
        credentials: 'same-origin',
        headers: {
            'Content-Type': 'application/json',
            'X-XSRF-TOKEN': xsrfToken(),
            'X-Requested-With': 'XMLHttpRequest',
        },
        body: body === undefined ? undefined : JSON.stringify(body),
    });
}

/** Payment settings (source settings.html): grouped numbers + method chips. */
export default function PaymentSettings({ global_methods, grouped }: Props) {
    const [groups, setGroups] = useState<Group[]>(grouped);
    const [blocked, setBlocked] = useState<number[]>([]);
    const [number, setNumber] = useState('');
    const [selected, setSelected] = useState<number[]>([]);
    const [editing, setEditing] = useState<string | null>(null);
    const [error, setError] = useState('');

    const refresh = async () => {
        const res = await api('/payments/api/methods/list-grouped/');
        if (res.ok) {
            const data = (await res.json()) as { grouped: Group[] };
            setGroups(data.grouped);
        }
        const used = await api('/payments/api/used-methods/');
        if (used.ok) {
            const data = (await used.json()) as { used_method_ids: number[] };
            setBlocked(data.used_method_ids);
        }
    };

    useEffect(() => {
        void refresh();
    }, []);

    const toggleChip = (id: number) => {
        if (blocked.includes(id)) return;
        setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
    };

    const save = async () => {
        setError('');
        const res = await api('/payments/api/methods/batch-save/', {
            account_number: number.trim(),
            global_method_ids: selected,
            old_account_number: editing ?? '',
        });
        if (!res.ok) {
            const data = (await res.json().catch(() => ({}))) as { error?: string };
            setError(data.error ?? 'Could not save.');
            return;
        }
        setNumber('');
        setSelected([]);
        setEditing(null);
        await refresh();
    };

    const startEdit = (group: Group) => {
        setEditing(group.account_number);
        setNumber(group.account_number);
        setSelected(group.global_method_ids.filter((id) => !blocked.includes(id)));
    };

    const remove = async (group: Group) => {
        await api('/payments/api/methods/batch-delete/', { account_number: group.account_number });
        if (editing === group.account_number) {
            setEditing(null);
            setNumber('');
            setSelected([]);
        }
        await refresh();
    };

    const nameOf = (id: number) => global_methods.find((g) => g.id === id)?.name ?? `#${id}`;

    return (
        <Layout>
            <div className="mx-auto max-w-[680px] py-8">
                <h1 className="mb-1 font-display text-[1.6rem] font-extrabold">Payment Settings</h1>
                <p className="mb-2 text-sm" style={{ color: 'var(--muted)' }}>
                    Save your payment numbers once — they are reused for coin orders and Instagram work.
                </p>

                {error && (
                    <div
                        className="my-3 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(239,68,68,0.1)',
                            border: '1px solid rgba(239,68,68,0.3)',
                            color: '#fca5a5',
                        }}
                    >
                        {error}
                    </div>
                )}

                <div className="mb-2 mt-6 flex items-center gap-2 font-display text-[1.1rem] font-bold">
                    <i className="fas fa-plus-circle text-sm" style={{ color: 'var(--accent)' }} />
                    {editing ? 'Edit Number' : 'Add New Number'}
                </div>
                <div
                    className="rounded-2xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <input
                        value={number}
                        onChange={(e) => setNumber(e.target.value)}
                        placeholder="Account number"
                        className="mb-4 w-full rounded-[10px] px-4 py-2.5 text-sm outline-none"
                        style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                    />
                    <div className="mb-4 flex flex-wrap gap-2">
                        {global_methods.map((g) => {
                            const isBlocked = blocked.includes(g.id);
                            const isOn = selected.includes(g.id);
                            return (
                                <button
                                    key={g.id}
                                    type="button"
                                    disabled={isBlocked}
                                    onClick={() => toggleChip(g.id)}
                                    className="rounded-full px-3.5 py-1.5 text-sm font-semibold"
                                    style={{
                                        background: isOn ? 'var(--accent)' : 'rgba(255,255,255,0.05)',
                                        color: isOn ? '#0a0e17' : 'var(--fg)',
                                        border: '1px solid var(--border)',
                                        opacity: isBlocked ? 0.4 : 1,
                                        cursor: isBlocked ? 'not-allowed' : 'pointer',
                                    }}
                                    title={isBlocked ? 'Already used today' : undefined}
                                >
                                    {g.name}
                                </button>
                            );
                        })}
                    </div>
                    <div className="flex gap-2">
                        <button
                            type="button"
                            onClick={save}
                            className="rounded-[10px] px-4 py-2 text-sm font-semibold"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            Save
                        </button>
                        {editing && (
                            <button
                                type="button"
                                onClick={() => {
                                    setEditing(null);
                                    setNumber('');
                                    setSelected([]);
                                }}
                                className="rounded-[10px] px-4 py-2 text-sm font-semibold"
                                style={{
                                    background: 'rgba(255,255,255,0.05)',
                                    color: 'var(--muted)',
                                    border: '1px solid var(--border)',
                                }}
                            >
                                Cancel
                            </button>
                        )}
                    </div>
                </div>

                <div className="mb-2 mt-6 flex items-center gap-2 font-display text-[1.1rem] font-bold">
                    <i className="fas fa-save text-sm" style={{ color: 'var(--accent)' }} /> Your Saved Numbers
                </div>
                <div className="flex flex-col gap-3">
                    {groups.map((group) => (
                        <div
                            key={group.account_number}
                            className="flex items-center gap-3 rounded-2xl px-5 py-4"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                        >
                            <div className="min-w-0 flex-1">
                                <div className="font-display font-bold">{group.account_number}</div>
                                <div className="text-xs" style={{ color: 'var(--muted)' }}>
                                    {group.global_method_ids.map(nameOf).join(' · ')}
                                </div>
                            </div>
                            <button
                                type="button"
                                onClick={() => startEdit(group)}
                                className="rounded-[10px] px-3.5 py-2 text-sm font-semibold"
                                style={{
                                    background: 'rgba(255,255,255,0.05)',
                                    border: '1px solid var(--border)',
                                    color: 'var(--fg)',
                                }}
                            >
                                <i className="fas fa-pen mr-1.5" /> Edit
                            </button>
                            <button
                                type="button"
                                onClick={() => remove(group)}
                                className="rounded-[10px] px-3.5 py-2 text-sm font-semibold"
                                style={{ background: 'rgba(239,68,68,0.12)', color: '#ef4444' }}
                            >
                                <i className="fas fa-trash mr-1.5" /> Delete
                            </button>
                        </div>
                    ))}
                    {groups.length === 0 && (
                        <p className="text-sm" style={{ color: 'var(--muted)' }}>
                            No saved numbers yet.
                        </p>
                    )}
                </div>
            </div>
        </Layout>
    );
}
