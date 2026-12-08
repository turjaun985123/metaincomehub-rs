import { Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

interface Props {
    session_title: string;
    username: string;
    target_date: string;
    total_rows: number;
    ok_count: number;
    duplicate_count: number;
}

/** Instagram work — submission success (source success.html). */
export default function InstagramSuccess({
    session_title,
    username,
    target_date,
    total_rows,
    ok_count,
    duplicate_count,
}: Props) {
    const rows: Array<[string, string]> = [
        ['Username', username],
        ['Target Date', target_date],
        ['Total Rows', String(total_rows)],
        ['New IDs', String(ok_count)],
        ['Duplicates', String(duplicate_count)],
    ];
    return (
        <Layout>
            <div className="mx-auto max-w-[560px] py-12 text-center">
                <div
                    className="mx-auto mb-5 flex items-center justify-center rounded-full text-4xl"
                    style={{ width: 72, height: 72, background: 'var(--accent-dim)', color: 'var(--accent)' }}
                >
                    <i className="fas fa-check-circle" />
                </div>
                <h1 className="mb-2 font-display text-2xl font-extrabold">Submission Successful!</h1>
                <p className="mb-6 text-sm" style={{ color: 'var(--muted)' }}>
                    Your file has been submitted for <strong style={{ color: 'var(--fg)' }}>{session_title}</strong>
                </p>
                <div
                    className="mb-6 flex flex-col gap-3 rounded-2xl p-5 text-left"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                >
                    {rows.map(([label, value]) => (
                        <div key={label} className="flex items-center gap-2.5 text-sm">
                            <i className="fas fa-circle text-[6px]" style={{ color: 'var(--accent)' }} />
                            <span style={{ color: 'var(--muted)' }}>{label}:</span>
                            <strong>{value}</strong>
                        </div>
                    ))}
                </div>
                <Link
                    href="/instagram-work/"
                    className="inline-block rounded-[10px] px-5 py-2.5 font-display text-sm font-bold"
                    style={{ background: 'var(--accent)', color: '#0a0e17' }}
                >
                    Back to Sessions
                </Link>
            </div>
        </Layout>
    );
}
