import { Link, router, usePage } from '@inertiajs/react';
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
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Admin · <span style={{ color: 'var(--accent)' }}>Submissions</span>
                </h1>
                <AdminNav current="/admin/submissions/" />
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
                {flash?.status && (
                    <div
                        className="mb-4 rounded-[10px] px-4 py-3 text-sm"
                        style={{
                            background: 'rgba(0,230,138,0.08)',
                            border: '1px solid rgba(0,230,138,0.3)',
                            color: 'var(--accent)',
                        }}
                    >
                        {flash.status}
                    </div>
                )}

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
                        className="rounded-[10px] px-3 py-2 text-sm outline-none"
                        style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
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
                            className="rounded-[10px] px-3 py-2 text-sm outline-none"
                            style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                        />
                        <button
                            type="submit"
                            className="rounded-[10px] px-3.5 py-2 text-sm font-semibold"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            Search
                        </button>
                    </form>
                    <span className="ml-auto text-sm" style={{ color: 'var(--muted)' }}>
                        {total_count} total
                    </span>
                </div>

                <div
                    className="mb-5 flex flex-wrap items-center gap-2 rounded-2xl p-4"
                    style={{ background: 'var(--card)', border: '1px solid rgba(239,68,68,0.25)' }}
                >
                    <span className="text-sm font-semibold" style={{ color: '#f87171' }}>
                        <i className="fas fa-triangle-exclamation mr-1.5" /> Delete all except last
                    </span>
                    <input
                        type="number"
                        min={0}
                        value={keepLast}
                        onChange={(e) => setKeepLast(e.target.value)}
                        className="w-20 rounded-lg px-2.5 py-1.5 text-sm outline-none"
                        style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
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
                        className="rounded-lg px-3.5 py-1.5 text-sm font-semibold"
                        style={{ background: 'rgba(239,68,68,0.15)', color: '#f87171' }}
                    >
                        Delete older
                    </button>
                </div>

                <div className="flex flex-col gap-2.5">
                    {submissions.map((s) => (
                        <div
                            key={s.id}
                            className="flex flex-wrap items-center gap-x-4 gap-y-1 rounded-2xl px-4 py-3 text-sm"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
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
                        <p className="py-6 text-center text-sm" style={{ color: 'var(--muted)' }}>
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
