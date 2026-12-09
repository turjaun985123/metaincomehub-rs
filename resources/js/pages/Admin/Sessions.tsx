import { Head, Link, router, usePage } from '@inertiajs/react';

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
            <Head title="Admin · Sessions" />
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="adm-title">
                    Admin · <span>Sessions</span>
                </h1>
                <AdminNav current="/admin/sessions/" />
                {flash?.status && (
                    <div className="adm-success">{flash.status}</div>
                )}
                <div className="mb-5">
                    <Link href="/admin/sessions/new/" className="adm-btn adm-btn-accent">
                        + New Session
                    </Link>
                </div>
                <div className="flex flex-col gap-3">
                    {sessions.map((s) => (
                        <div key={s.id} className="adm-card">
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
                                    className="adm-btn"
                                    style={{ padding: '0.4rem 0.9rem', fontSize: '0.85rem' }}
                                >
                                    Edit
                                </Link>
                                <Link
                                    href={`/admin/sessions/${s.id}/download/`}
                                    className="adm-btn"
                                    style={{ padding: '0.4rem 0.9rem', fontSize: '0.85rem' }}
                                >
                                    <i className="fas fa-download mr-1.5" /> Download
                                </Link>
                                <Link
                                    href={`/admin/sessions/${s.id}/report/`}
                                    className="adm-btn"
                                    style={{ padding: '0.4rem 0.9rem', fontSize: '0.85rem' }}
                                >
                                    <i className="fas fa-file-invoice-dollar mr-1.5" /> Process Report
                                </Link>
                                <button
                                    type="button"
                                    onClick={() => router.post(`/admin/sessions/${s.id}/toggle/`)}
                                    className={`adm-btn ${s.is_active ? 'adm-btn-danger' : 'adm-btn-accent'}`}
                                    style={{ padding: '0.4rem 0.9rem', fontSize: '0.85rem' }}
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
                                    className="adm-btn adm-btn-danger"
                                    style={{ padding: '0.4rem 0.9rem', fontSize: '0.85rem' }}
                                >
                                    <i className="fas fa-trash" />
                                </button>
                            </div>
                        </div>
                    ))}
                    {sessions.length === 0 && <p className="adm-muted">No sessions yet.</p>}
                </div>
            </div>
        </Layout>
    );
}
