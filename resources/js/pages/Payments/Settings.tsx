import { Head } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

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

/** Payment settings (source payments/settings.html): grouped numbers +
 * method chips, feedback through the original's toast. Markup and
 * classes are the template's own (see resources/css/app.css). */
export default function PaymentSettings({ global_methods, grouped }: Props) {
    const [groups, setGroups] = useState<Group[]>(grouped);
    const [blocked, setBlocked] = useState<number[]>([]);
    const [number, setNumber] = useState('');
    const [selected, setSelected] = useState<number[]>([]);
    const [editing, setEditing] = useState<string | null>(null);
    const [toast, setToast] = useState<{ message: string; error: boolean } | null>(null);
    const toastTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

    const showToast = (message: string, error = false) => {
        setToast({ message, error });
        if (toastTimer.current) clearTimeout(toastTimer.current);
        toastTimer.current = setTimeout(() => setToast(null), 2500);
    };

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
        if (!number.trim()) {
            showToast('Enter an account number', true);
            return;
        }
        if (selected.length === 0) {
            showToast('Select at least one payment method', true);
            return;
        }
        const wasEditing = editing !== null;
        const res = await api('/payments/api/methods/batch-save/', {
            account_number: number.trim(),
            global_method_ids: selected,
            old_account_number: editing ?? '',
        });
        if (!res.ok) {
            const data = (await res.json().catch(() => ({}))) as { error?: string };
            showToast(data.error ?? 'Error saving', true);
            return;
        }
        setNumber('');
        setSelected([]);
        setEditing(null);
        await refresh();
        showToast(wasEditing ? 'Number updated!' : 'Number saved!');
    };

    const startEdit = (group: Group) => {
        setEditing(group.account_number);
        setNumber(group.account_number);
        setSelected(group.global_method_ids.filter((id) => !blocked.includes(id)));
    };

    const cancelEdit = () => {
        setEditing(null);
        setNumber('');
        setSelected([]);
    };

    const remove = async (group: Group) => {
        if (!window.confirm(`Remove "${group.account_number}" from all payment methods?`)) return;
        await api('/payments/api/methods/batch-delete/', { account_number: group.account_number });
        if (editing === group.account_number) {
            setEditing(null);
            setNumber('');
            setSelected([]);
        }
        await refresh();
        showToast('Number removed');
    };

    const nameOf = (id: number) => global_methods.find((g) => g.id === id)?.name ?? `#${id}`;

    return (
        <Layout>
            <Head title="Payment Settings | MetaIncomeHub" />
            <div className="settings-wrap">
                <button type="button" className="back-link" onClick={() => window.history.back()}>
                    <i className="fas fa-arrow-left" /> Back
                </button>
                <h1 className="page-title">
                    <i className="fas fa-gear" /> Payment Settings
                </h1>
                <p className="page-sub">
                    Save your payment account numbers here. One number can be used for multiple payment methods.
                </p>

                <div className="section-title">
                    <i className="fas fa-plus-circle" /> <span>{editing ? 'Edit Number' : 'Add New Number'}</span>
                </div>
                <div className="form-card">
                    <input
                        type="text"
                        value={number}
                        onChange={(e) => setNumber(e.target.value)}
                        placeholder="Enter your phone or account number"
                        autoComplete="off"
                    />
                    <div className="chip-grid">
                        {global_methods.map((g) => {
                            const isBlocked = blocked.includes(g.id);
                            const isOn = selected.includes(g.id);
                            return (
                                <span
                                    key={g.id}
                                    className={`chip${isOn ? ' selected' : ''}${isBlocked ? ' blocked' : ''}`}
                                    onClick={() => toggleChip(g.id)}
                                    title={isBlocked ? 'Already used today' : undefined}
                                >
                                    {g.name}
                                </span>
                            );
                        })}
                    </div>
                    <div className="form-actions">
                        <button type="button" className="btn btn-save" onClick={save}>
                            Save
                        </button>
                        {editing && (
                            <button type="button" className="btn btn-cancel" onClick={cancelEdit}>
                                Cancel
                            </button>
                        )}
                    </div>
                </div>

                <div className="section-title">
                    <i className="fas fa-save" /> Your Saved Numbers
                </div>
                <div>
                    {groups.map((group) => (
                        <div key={group.account_number} className="saved-card">
                            <div className="number">{group.account_number}</div>
                            <div className="badges">
                                {group.global_method_ids.map((id) => (
                                    <span key={id} className="badge-method">
                                        {nameOf(id)}
                                    </span>
                                ))}
                            </div>
                            <div className="actions">
                                <button type="button" className="btn btn-edit" onClick={() => startEdit(group)}>
                                    <i className="fas fa-pen" /> Edit
                                </button>
                                <button type="button" className="btn btn-delete" onClick={() => remove(group)}>
                                    <i className="fas fa-trash" /> Delete
                                </button>
                            </div>
                        </div>
                    ))}
                    {groups.length === 0 && <div className="empty-state">No saved numbers yet.</div>}
                </div>
            </div>

            <div className={`toast${toast ? ' show' : ''}${toast?.error ? ' error' : ''}`}>{toast?.message}</div>
        </Layout>
    );
}
