import { Link } from '@inertiajs/react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface Props {
    stats: Record<string, number>;
}

const CARDS: Array<[string, string, string]> = [
    ['users', 'Users', '/admin/users/'],
    ['profiles', 'Telegram Profiles', '/admin/users/'],
    ['banned', 'Banned Profiles', '/admin/users/'],
    ['coins', 'Coins', '/admin/coins/'],
    ['orders_pending', 'Pending Orders', '/admin/orders/?status=pending'],
    ['orders_approved', 'Approved Orders', '/admin/orders/?status=approved'],
    ['orders_cancelled', 'Cancelled Orders', '/admin/orders/?status=cancelled'],
    ['submissions', 'Submissions', '/admin/submissions/'],
    ['broadcasts', 'Broadcasts', '/admin/broadcast/'],
];

export default function AdminDashboard({ stats }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    Admin · <span style={{ color: 'var(--accent)' }}>Dashboard</span>
                </h1>
                <AdminNav current="/admin/" />
                <div className="grid gap-4 sm:grid-cols-3">
                    {CARDS.map(([key, label, href]) => (
                        <Link
                            key={key}
                            href={href}
                            className="rounded-2xl p-5"
                            style={{ background: 'var(--card)', border: '1px solid var(--border)', color: 'inherit' }}
                        >
                            <div className="font-display text-3xl font-extrabold" style={{ color: 'var(--accent)' }}>
                                {stats[key] ?? 0}
                            </div>
                            <div className="mt-1 text-sm" style={{ color: 'var(--muted)' }}>
                                {label}
                            </div>
                        </Link>
                    ))}
                </div>
            </div>
        </Layout>
    );
}
