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

/** Shared navigation for the custom admin panel — styled in the site's
 * design language (.admin-nav in resources/css/app.css). */
export default function AdminNav({ current }: { current: string }) {
    return (
        <nav className="admin-nav">
            {LINKS.map(([href, label]) => {
                const active = current === href;
                return (
                    <Link key={href} href={href} className={`admin-nav-link${active ? ' active' : ''}`}>
                        {label}
                    </Link>
                );
            })}
            <Link href="/admin/logout/" method="post" as="button" className="admin-nav-link">
                Logout
            </Link>
        </nav>
    );
}
