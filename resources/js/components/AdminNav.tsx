import { Link } from '@inertiajs/react';

const LINKS: Array<[string, string]> = [
    ['/admin/', 'Dashboard'],
    ['/admin/orders/', 'Orders'],
    ['/admin/coins/', 'Coins'],
    ['/admin/broadcast/', 'Broadcast'],
    ['/admin/sessions/', 'Sessions'],
    ['/admin/submissions/', 'Submissions'],
    ['/admin/users/', 'Users'],
    ['/admin/configs/', 'Configs'],
];

/** Shared navigation for the custom admin panel. */
export default function AdminNav({ current }: { current: string }) {
    return (
        <nav className="mb-6 flex flex-wrap gap-2">
            {LINKS.map(([href, label]) => {
                const active = current === href;
                return (
                    <Link
                        key={href}
                        href={href}
                        className="rounded-full px-3.5 py-1.5 text-sm font-semibold"
                        style={{
                            background: active ? 'var(--accent)' : 'rgba(255,255,255,0.05)',
                            color: active ? '#0a0e17' : 'var(--fg)',
                            border: '1px solid var(--border)',
                        }}
                    >
                        {label}
                    </Link>
                );
            })}
        </nav>
    );
}
