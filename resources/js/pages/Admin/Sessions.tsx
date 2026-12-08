import { Link, router, usePage } from '@inertiajs/react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface SessionItem {
    id: number;
    title: string;
    description: string;
    is_active: boolean;
    is_open: boolean;
    open_time: string;
    close_time: string;
    target_date: string;
    target_count: number;
}

export default function AdminSessions({ sessions }: { sessions: SessionItem[] }) {
    const page = usePage();
    const flash = page.flash as { status?: string } | undefined;
    return (
        <Layout>
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Admin · <span style={{ color: 'var(--accent)' }}>Sessions</span>
                </h1>
                <AdminNav current="/admin/sessions/" />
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
                <div className="mb-5">
                    <Link
                        href="/admin/sessions/new/"
                        className="inline-block rounded-[10px] px-4 py-2 font-display text-sm font-bold"
                        style={{ background: 'var(--accent)', color: '#0a0e17' }}
                    >
                        + New Session
                    </Link>
                </div>
                <div className="flex flex-col gap-3">
                    {sessions.map((s) => (
                        <div
                            key={s.id}
                            className="rounded-2xl p-4"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                        >
                            <div className="flex flex-wrap items-center gap-2.5">
                                <span className="font-display font-bold">{s.title}</span>
                                <span
                                    className="rounded-full px-2.5 py-0.5 text-xs font-bold"
                                    style={{
                                        background: s.is_active ? 'var(--accent-dim)' : 'rgba(239,68,68,0.12)',
                                        color: s.is_active ? 'var(--accent)' : '#f87171',
                                    }}
                                >
                                    {s.is_active ? (s.is_open ? 'Open now' : 'Active') : 'Stopped'}
                                </span>
                                <span className="ml-auto text-xs" style={{ color: 'var(--muted)' }}>
                                    {s.open_time} – {s.close_time} · Target {s.target_date} · {s.target_count}{' '}
                                    submissions
                                </span>
                            </div>
                            <div className="mt-3 flex flex-wrap gap-2 text-sm">
                                <Link
                                    href={`/admin/sessions/${s.id}/edit/`}
                                    className="rounded-lg px-3 py-1.5 font-semibold"
                                    style={{
                                        background: 'rgba(255,255,255,0.05)',
                                        border: '1px solid var(--border)',
                                        color: 'var(--fg)',
                                    }}
                                >
                                    Edit
                                </Link>
                                <Link
                                    href={`/admin/sessions/${s.id}/download/`}
                                    className="rounded-lg px-3 py-1.5 font-semibold"
                                    style={{
                                        background: 'rgba(255,255,255,0.05)',
                                        border: '1px solid var(--border)',
                                        color: 'var(--fg)',
                                    }}
                                >
                                    <i className="fas fa-download mr-1.5" /> Download
                                </Link>
                                <Link
                                    href={`/admin/sessions/${s.id}/report/`}
                                    className="rounded-lg px-3 py-1.5 font-semibold"
                                    style={{
                                        background: 'rgba(255,255,255,0.05)',
                                        border: '1px solid var(--border)',
                                        color: 'var(--fg)',
                                    }}
                                >
                                    <i className="fas fa-file-invoice-dollar mr-1.5" /> Process Report
                                </Link>
                                <button
                                    type="button"
                                    onClick={() => router.post(`/admin/sessions/${s.id}/toggle/`)}
                                    className="rounded-lg px-3 py-1.5 font-semibold"
                                    style={{
                                        background: s.is_active ? 'rgba(239,68,68,0.12)' : 'var(--accent)',
                                        color: s.is_active ? '#f87171' : '#0a0e17',
                                    }}
                                >
                                    {s.is_active ? 'Stop (emergency)' : 'Start'}
                                </button>
                                <button
                                    type="button"
                                    onClick={() => {
                                        if (window.confirm(`Delete session "${s.title}"?`)) {
                                            router.post(`/admin/sessions/${s.id}/delete/`);
                                        }
                                    }}
                                    className="rounded-lg px-3 py-1.5 font-semibold"
                                    style={{ background: 'rgba(239,68,68,0.1)', color: '#f87171' }}
                                >
                                    <i className="fas fa-trash" />
                                </button>
                            </div>
                        </div>
                    ))}
                    {sessions.length === 0 && (
                        <p className="text-sm" style={{ color: 'var(--muted)' }}>
                            No sessions yet.
                        </p>
                    )}
                </div>
            </div>
        </Layout>
    );
}
