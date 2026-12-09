import { Head, Link, router, usePage } from '@inertiajs/react';
import { useRef, useState } from 'react';

import Layout, { type SharedTelegramUser } from '../../components/Layout';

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
    session: {
        id: number;
        title: string;
        description: string;
        target_date: string;
        open_datetime: string;
        close_datetime: string;
    };
    columns: Column[];
    methods: Method[];
    errors: string[];
    has_existing_payments: boolean;
}

/** Instagram work — Excel submission form (source instagram_work/submit.html).
 * Markup and classes are the template's own (see resources/css/app.css);
 * the identity block reads the shared telegram_user prop (the original's
 * unauthenticated username input is unreachable behind the RS gate — the
 * server derives identity from the session). */
export default function InstagramSubmit({ session, columns, methods, errors, has_existing_payments }: Props) {
    const { telegram_user } = usePage<{ telegram_user: SharedTelegramUser | null }>().props;
    const [idCount, setIdCount] = useState('');
    const [selected, setSelected] = useState<number[]>([]);
    const [fileName, setFileName] = useState('');
    const [busy, setBusy] = useState(false);
    const fileRef = useRef<HTMLInputElement>(null);

    const requiredCount = columns.filter((c) => c.is_required).length;
    const optionalCount = columns.length - requiredCount;
    const ready = fileName !== '' && selected.length > 0;

    const toggle = (id: number, disabled: boolean) => {
        if (disabled) return;
        setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
    };

    const submit = (e: React.FormEvent) => {
        e.preventDefault();
        const file = fileRef.current?.files?.[0];
        const data = new FormData();
        data.append('id_count', idCount);
        if (file) data.append('excel_file', file);
        data.append('saved_method_ids', JSON.stringify(selected));
        setBusy(true);
        window.dispatchEvent(new CustomEvent('mih:loader-show', { detail: { message: 'Submitting...' } }));
        router.post(`/instagram-work/submit/${session.id}/`, data, {
            forceFormData: true,
            onFinish: () => {
                setBusy(false);
                window.dispatchEvent(new CustomEvent('mih:loader-hide'));
            },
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

    return (
        <Layout>
            <Head title={`Submit — ${session.title} | MetaIncomeHub`} />
            <div className="submit-wrap">
                <div className="submit-header">
                    <Link href="/instagram-work/" className="back-link">
                        <i className="fas fa-arrow-left text-xs" /> Back to sessions
                    </Link>
                    <h2>{session.title}</h2>
                    <p>Fill in the form and upload your Excel file to submit.</p>
                </div>

                {session.description && <div className="session-description-submit">{session.description}</div>}

                <div className="session-info-bar">
                    <span>
                        <i className="fas fa-calendar-day" style={{ color: 'var(--accent)' }} /> Target Date:{' '}
                        <strong>{session.target_date}</strong>
                    </span>
                    <span>
                        <i className="fas fa-clock" style={{ color: 'var(--accent)' }} /> Opens: {session.open_datetime}
                    </span>
                    <span>
                        <i className="fas fa-clock" style={{ color: 'var(--muted)' }} /> Closes:{' '}
                        {session.close_datetime}
                    </span>
                </div>

                {columns.length > 0 && (
                    <div className="col-spec">
                        <h4>
                            <i className="fas fa-table" style={{ color: 'var(--accent)', marginRight: '0.4rem' }} />
                            Expected Excel Columns
                        </h4>
                        <div className="col-tags">
                            {columns.map((col, index) => (
                                <span key={col.id} className={`col-tag ${col.is_required ? 'required' : 'optional'}`}>
                                    Col {index + 1}: {col.label}
                                    {!col.is_required && ' (optional)'}
                                </span>
                            ))}
                        </div>
                        <p style={{ marginTop: '0.65rem', color: 'var(--muted)', fontSize: '0.78rem' }}>
                            Your file must have at least {requiredCount} column(s).
                            {optionalCount > 0 && ` Optional: ${optionalCount} more column(s) accepted.`}
                        </p>
                    </div>
                )}

                {errors.length > 0 && (
                    <div className="error-box">
                        <h4>
                            <i className="fas fa-triangle-exclamation" /> Problems with your file
                        </h4>
                        <ul>
                            {errors.map((err) => (
                                <li key={err}>{err}</li>
                            ))}
                        </ul>
                    </div>
                )}

                <div className="form-card">
                    <form onSubmit={submit}>
                        <div className="form-group">
                            <label className="form-label">Your Telegram Account</label>
                            {telegram_user && (
                                <div style={{ display: 'flex', alignItems: 'center', gap: '12px', padding: '8px 0' }}>
                                    <div
                                        style={{
                                            width: '44px',
                                            height: '44px',
                                            borderRadius: '50%',
                                            background: 'var(--accent)',
                                            display: 'flex',
                                            alignItems: 'center',
                                            justifyContent: 'center',
                                            fontWeight: 700,
                                            fontSize: '18px',
                                            color: 'var(--bg)',
                                        }}
                                    >
                                        {telegram_user.first_name?.[0] ?? '?'}
                                    </div>
                                    <div>
                                        <div style={{ fontWeight: 600, color: 'var(--fg)' }}>
                                            {telegram_user.first_name}
                                            {telegram_user.last_name ? ` ${telegram_user.last_name}` : ''}
                                        </div>
                                        <div style={{ fontSize: '0.85rem', color: 'var(--muted)' }}>
                                            {telegram_user.username
                                                ? `@${telegram_user.username}`
                                                : `tg:${telegram_user.telegram_id}`}
                                        </div>
                                    </div>
                                </div>
                            )}
                        </div>

                        <div className="form-group">
                            <label className="form-label">
                                Payment Methods
                                {has_existing_payments && (
                                    <span
                                        style={{
                                            color: 'var(--accent)',
                                            fontSize: '0.75rem',
                                            fontWeight: 500,
                                            textTransform: 'none',
                                            marginLeft: '0.5rem',
                                        }}
                                    >
                                        <i className="fas fa-check" /> Already submitted today
                                    </span>
                                )}
                            </label>

                            {methods.length > 0 ? (
                                <div style={{ display: 'flex', flexDirection: 'column', gap: '0.6rem' }}>
                                    {methods.map((m) => (
                                        <label
                                            key={m.id}
                                            className={`saved-method-item${m.disabled ? ' is-disabled' : ''}`}
                                        >
                                            <input
                                                type="checkbox"
                                                disabled={m.disabled}
                                                checked={selected.includes(m.id)}
                                                onChange={() => toggle(m.id, m.disabled)}
                                            />
                                            <span className="sm-name">{m.name}</span>
                                            <code>{m.account_number}</code>
                                        </label>
                                    ))}
                                </div>
                            ) : (
                                <p style={{ color: 'var(--muted)', fontSize: '0.85rem', marginTop: '0.5rem' }}>
                                    No saved payment methods.{' '}
                                    <Link href="/payments/settings/" style={{ color: 'var(--accent)' }}>
                                        Add one in Settings
                                    </Link>
                                    .
                                </p>
                            )}
                        </div>

                        <div className="form-group">
                            <label className="form-label">ID Count</label>
                            <input
                                type="number"
                                min={1}
                                value={idCount}
                                onChange={(e) => setIdCount(e.target.value)}
                                className="form-input"
                            />
                        </div>

                        <div className="form-group">
                            <label className="form-label">Excel File (.xlsx / .xls)</label>
                            <label className="form-file-label" htmlFor="ig-excel-file">
                                <span className="file-icon">
                                    <i className="fas fa-folder-open" />
                                </span>
                                <span className="file-text">
                                    <strong>Click to choose file</strong> or drag and drop
                                    <br />
                                    Only .xlsx and .xls files accepted
                                </span>
                            </label>
                            <input
                                ref={fileRef}
                                id="ig-excel-file"
                                type="file"
                                accept=".xlsx,.xls"
                                className="form-file"
                                onChange={(e) => setFileName(e.target.files?.[0]?.name ?? '')}
                            />
                            <p className="file-selected-name">{fileName ? `✓ ${fileName}` : ''}</p>
                        </div>

                        <button type="submit" className="btn-submit-form" disabled={busy || !ready}>
                            <i className="fas fa-paper-plane text-sm" style={{ marginRight: '0.25rem' }} /> Submit
                        </button>

                        <div className="submit-reqs">
                            <p className="submit-reqs-title">
                                <i className="fas fa-tasks" /> Complete to submit
                            </p>
                            {reqRow(fileName !== '', 'Upload Excel file')}
                            {reqRow(selected.length > 0, 'Select a payment method')}
                        </div>
                    </form>
                </div>
            </div>
        </Layout>
    );
}
