import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface SubmissionItem {
    id: number;
    username: string;
    session_title: string;
    target_date: string;
    id_count: number;
    ok_count: number;
    row_count: number;
    submitted_at: string;
}

interface Props {
    submissions: SubmissionItem[];
    sessions: Array<{ id: number; title: string }>;
    session_id: number | null;
    q: string;
    total_count: number;
}

export default function AdminSubmissions({ submissions, sessions, session_id, q, total_count }: Props) {
    const page = usePage();
    const flash = page.flash as { error?: string; status?: string } | undefined;
    const [keepLast, setKeepLast] = useState('5');
    const [search, setSearch] = useState(q);

    return (
        <Layout>
            <Head title="Admin · Submissions" />
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="adm-title">
                    Admin · <span>Submissions</span>
                </h1>
                <AdminNav current="/admin/submissions/" />
                {flash?.error && <div className="adm-error">{flash.error}</div>}
                {flash?.status && <div className="adm-success">{flash.status}</div>}

                <div className="mb-4 flex flex-wrap items-center gap-2">
                    <select
                        value={session_id ?? ''}
                        onChange={(e) =>
                            router.get(
                                e.target.value
                                    ? `/admin/submissions/?session_id=${e.target.value}`
                                    : '/admin/submissions/',
                            )
                        }
                        className="adm-select"
                        style={{ width: 'auto', padding: '0.5rem 0.8rem', fontSize: '0.88rem' }}
                    >
                        <option value="">All sessions</option>
                        {sessions.map((s) => (
                            <option key={s.id} value={s.id}>
                                {s.title}
                            </option>
                        ))}
                    </select>
                    <form
                        className="flex gap-2"
                        onSubmit={(e) => {
                            e.preventDefault();
                            router.get(`/admin/submissions/?q=${encodeURIComponent(search)}`);
                        }}
                    >
                        <input
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                            placeholder="Search username"
                            className="adm-input"
                            style={{ width: '200px', padding: '0.5rem 0.8rem', fontSize: '0.88rem' }}
                        />
                        <button type="submit" className="adm-btn adm-btn-accent" style={{ padding: '0.5rem 1rem' }}>
                            Search
                        </button>
                    </form>
                    <span className="ml-auto text-sm" style={{ color: 'var(--muted)' }}>
                        {total_count} total
                    </span>
                </div>

                <div
                    className="adm-card mb-5 flex flex-wrap items-center gap-2"
                    style={{ borderColor: 'rgba(239,68,68,0.25)' }}
                >
                    <span className="text-sm font-semibold" style={{ color: '#f87171' }}>
                        <i className="fas fa-triangle-exclamation mr-1.5" /> Delete all except last
                    </span>
                    <input
                        type="number"
                        min={0}
                        value={keepLast}
                        onChange={(e) => setKeepLast(e.target.value)}
                        className="adm-input"
                        style={{ width: '5.5rem', padding: '0.4rem 0.6rem' }}
                    />
                    <span className="text-sm" style={{ color: 'var(--muted)' }}>
                        submissions{session_id ? ' in the selected session' : ''}
                    </span>
                    <button
                        type="button"
                        onClick={() => {
                            if (window.confirm('Delete the older submissions? This cannot be undone.')) {
                                router.post('/admin/submissions/delete-except-last/', {
                                    keep_last: keepLast,
                                    session_id: session_id ? String(session_id) : '',
                                });
                            }
                        }}
                        className="adm-btn adm-btn-danger"
                        style={{ padding: '0.4rem 0.9rem', fontSize: '0.85rem' }}
                    >
                        Delete older
                    </button>
                </div>

                <div className="flex flex-col gap-2.5">
                    {submissions.map((s) => (
                        <div
                            key={s.id}
                            className="adm-card flex flex-wrap items-center gap-x-4 gap-y-1"
                            style={{ padding: '0.8rem 1rem', fontSize: '0.88rem' }}
                        >
                            <span className="font-display font-bold">{s.username}</span>
                            <span style={{ color: 'var(--muted)' }}>{s.session_title}</span>
                            <span style={{ color: 'var(--muted)' }}>{s.target_date}</span>
                            <span className="ml-auto" style={{ color: 'var(--muted)' }}>
                                IDs {s.id_count} · OK {s.ok_count} · Rows {s.row_count} · {s.submitted_at}
                            </span>
                        </div>
                    ))}
                    {submissions.length === 0 && (
                        <p className="adm-muted" style={{ padding: '1.5rem 0', textAlign: 'center' }}>
                            No submissions found.
                        </p>
                    )}
                </div>
                <p className="mt-4 text-xs" style={{ color: 'var(--muted)' }}>
                    Showing the newest 200. Session downloads and reports live on the{' '}
                    <Link href="/admin/sessions/" style={{ color: 'var(--accent)' }}>
                        Sessions page
                    </Link>
                    .
                </p>
            </div>
        </Layout>
    );
}
