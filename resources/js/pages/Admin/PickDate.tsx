import { router } from '@inertiajs/react';
import { useRef, useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface Props {
    session: { id: number; title: string };
    today: string;
    mode: 'download' | 'report';
}

/** Pick-a-date page for session downloads + report processing. */
export default function AdminPickDate({ session, today, mode }: Props) {
    const [date, setDate] = useState(today);
    const fileRef = useRef<HTMLInputElement>(null);
    const [busy, setBusy] = useState(false);

    const download = () => {
        window.location.href = `/admin/sessions/${session.id}/download/?date=${date}`;
    };

    const processReport = () => {
        const file = fileRef.current?.files?.[0];
        if (!file) return;
        const data = new FormData();
        data.append('ok_file', file);
        data.append('target_date', date);
        setBusy(true);
        const xsrf = document.cookie.match(/XSRF-TOKEN=([^;]+)/)?.[1] ?? '';
        void fetch(`/admin/sessions/${session.id}/report/`, {
            method: 'POST',
            body: data,
            credentials: 'same-origin',
            headers: { 'X-XSRF-TOKEN': decodeURIComponent(xsrf) },
        })
            .then(async (res) => {
                if (!res.ok) {
                    router.reload();
                    return;
                }
                const blob = await res.blob();
                const url = URL.createObjectURL(blob);
                const a = document.createElement('a');
                a.href = url;
                a.download = `${session.title}_${date}_payment_report.xlsx`;
                a.click();
                URL.revokeObjectURL(url);
            })
            .finally(() => setBusy(false));
    };

    return (
        <Layout>
            <div className="mx-auto max-w-[560px] py-8">
                <h1 className="mb-1 font-display text-2xl font-extrabold">
                    {mode === 'download' ? 'Download Submissions' : 'Process Report'} —{' '}
                    <span style={{ color: 'var(--accent)' }}>{session.title}</span>
                </h1>
                <AdminNav current="/admin/sessions/" />
                <div
                    className="rounded-2xl p-5"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    <label className="mb-4 block text-sm font-semibold">
                        Target date
                        <input
                            type="date"
                            value={date}
                            onChange={(e) => setDate(e.target.value)}
                            className="mt-1.5 w-full rounded-[10px] px-3.5 py-2.5 text-sm outline-none"
                            style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                        />
                    </label>
                    {mode === 'report' && (
                        <label className="mb-4 block text-sm font-semibold">
                            OK list file (.txt or .xlsx)
                            <input
                                ref={fileRef}
                                type="file"
                                accept=".txt,.xlsx"
                                className="mt-1.5 w-full rounded-[10px] px-3.5 py-2.5 text-sm"
                                style={{ background: '#0a0e17', border: '1px solid var(--border)', color: 'var(--fg)' }}
                            />
                        </label>
                    )}
                    <button
                        type="button"
                        disabled={busy}
                        onClick={mode === 'download' ? download : processReport}
                        className="rounded-[10px] px-5 py-2.5 font-display text-sm font-bold"
                        style={{ background: 'var(--accent)', color: '#0a0e17', opacity: busy ? 0.5 : 1 }}
                    >
                        {mode === 'download' ? (
                            <>
                                <i className="fas fa-download mr-2" /> Download Excel
                            </>
                        ) : (
                            <>
                                <i className="fas fa-gears mr-2" /> Process &amp; Download Report
                            </>
                        )}
                    </button>
                    {mode === 'report' && (
                        <p className="mt-3 text-xs" style={{ color: 'var(--muted)' }}>
                            Matching rows are marked OK, per-user totals are priced by the session tiers, earners
                            receive their payment report on Telegram, and the payment-report workbook downloads here.
                        </p>
                    )}
                </div>
            </div>
        </Layout>
    );
}
