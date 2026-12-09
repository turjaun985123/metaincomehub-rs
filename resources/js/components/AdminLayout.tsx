import { Link, usePage } from '@inertiajs/react';
import { useEffect, useState, type ReactNode } from 'react';

interface AdminUser {
    name: string;
    email: string;
}

interface SharedProps {
    admin_user: AdminUser | null;
    [key: string]: unknown;
}

interface TabItem {
    href: string;
    label: string;
    icon: string;
}

/** Primary bottom-tab sections (mobile-app shell). */
const TABS: TabItem[] = [
    { href: '/admin/', label: 'Home', icon: 'fa-solid fa-gauge-high' },
    { href: '/admin/orders/', label: 'Orders', icon: 'fa-solid fa-receipt' },
    { href: '/admin/coins/', label: 'Coins', icon: 'fa-solid fa-coins' },
    { href: '/admin/broadcast/', label: 'Broadcast', icon: 'fa-solid fa-tower-broadcast' },
];

/** Remaining sections, grouped under the "More" bottom sheet. Instagram
 * work (sessions + submissions) and the links/payments settings live
 * here alongside Users and Configs. */
const MORE_LINKS: TabItem[] = [
    { href: '/admin/users/', label: 'Users', icon: 'fa-solid fa-users' },
    { href: '/admin/sessions/', label: 'Instagram Sessions', icon: 'fa-brands fa-instagram' },
    { href: '/admin/submissions/', label: 'Submissions', icon: 'fa-solid fa-file-arrow-up' },
    { href: '/admin/configs/', label: 'Configs · Links · Payments', icon: 'fa-solid fa-sliders' },
];

const TITLES: Record<string, string> = {
    '/admin/': 'Dashboard',
    '/admin/orders/': 'Orders',
    '/admin/coins/': 'Coins',
    '/admin/broadcast/': 'Broadcast',
    '/admin/users/': 'Users',
    '/admin/sessions/': 'Instagram',
    '/admin/submissions/': 'Submissions',
    '/admin/configs/': 'Configs',
};

/**
 * Admin app shell — the custom admin panel is a self-contained mobile-app
 * style surface (user order 2026-12-09): slim top app-bar, content, and a
 * bottom tab bar. It deliberately renders NONE of the public site chrome
 * (no .nav-glass navbar, no .footer-glass footer); the public Layout is
 * untouched. Theme tokens are the project's own (dark surfaces, mint
 * accent, Space Grotesk/Outfit).
 */
export default function AdminLayout({ current, children }: { current: string; children: ReactNode }) {
    const { admin_user } = usePage<SharedProps>().props;
    const [moreOpen, setMoreOpen] = useState(false);

    const moreActive = MORE_LINKS.some((item) => item.href === current);
    const title = TITLES[current] ?? 'Admin';
    const initial = (admin_user?.name || 'A').charAt(0).toUpperCase();

    // More sheet: Escape closes; body scroll locks while open.
    useEffect(() => {
        if (!moreOpen) return;
        document.body.style.overflow = 'hidden';
        const onKey = (event: KeyboardEvent) => {
            if (event.key === 'Escape') setMoreOpen(false);
        };
        document.addEventListener('keydown', onKey);
        return () => {
            document.body.style.overflow = '';
            document.removeEventListener('keydown', onKey);
        };
    }, [moreOpen]);

    return (
        <div className="admin-app">
            {/* Top app-bar */}
            <header className="admin-appbar">
                <div className="admin-appbar-inner">
                    <div className="admin-appbar-brand">
                        <span className="flex items-baseline gap-0.5">
                            <span className="logo-text font-display text-base font-extrabold tracking-tight">
                                MetaIncomeHub
                            </span>
                            <span className="logo-dot" />
                        </span>
                        <span className="admin-appbar-section">{title}</span>
                    </div>
                    <div className="admin-appbar-actions">
                        {admin_user && (
                            <span className="admin-appbar-user" title={admin_user.email}>
                                <span className="admin-appbar-avatar">{initial}</span>
                                <span className="admin-appbar-name">{admin_user.name}</span>
                            </span>
                        )}
                        <Link
                            href="/admin/logout/"
                            method="post"
                            as="button"
                            className="admin-icon-btn"
                            aria-label="Log out"
                            title="Log out"
                        >
                            <i className="fa-solid fa-right-from-bracket" />
                        </Link>
                    </div>
                </div>
            </header>

            {/* Content */}
            <main className="admin-main">{children}</main>

            {/* More sheet (sections that don't fit the tab bar) */}
            {moreOpen && (
                <>
                    <div
                        className="admin-sheet-overlay"
                        onClick={() => setMoreOpen(false)}
                        aria-hidden="true"
                    />
                    <div className="admin-sheet" role="dialog" aria-label="More sections">
                        <div className="admin-sheet-handle" aria-hidden="true" />
                        {MORE_LINKS.map((item) => (
                            <Link
                                key={item.href}
                                href={item.href}
                                className={`admin-sheet-link${current === item.href ? ' active' : ''}`}
                                onClick={() => setMoreOpen(false)}
                            >
                                <i className={item.icon} />
                                {item.label}
                                <i className="fa-solid fa-chevron-right admin-sheet-chevron" />
                            </Link>
                        ))}
                        <Link href="/" className="admin-sheet-link" onClick={() => setMoreOpen(false)}>
                            <i className="fa-solid fa-globe" />
                            View public site
                            <i className="fa-solid fa-chevron-right admin-sheet-chevron" />
                        </Link>
                    </div>
                </>
            )}

            {/* Bottom tab bar */}
            <nav className="admin-tabbar" aria-label="Admin sections">
                <div className="admin-tabbar-inner">
                    {TABS.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            className={`admin-tab${current === item.href ? ' active' : ''}`}
                        >
                            <i className={item.icon} />
                            <span>{item.label}</span>
                        </Link>
                    ))}
                    <button
                        type="button"
                        className={`admin-tab${moreActive || moreOpen ? ' active' : ''}`}
                        onClick={() => setMoreOpen((open) => !open)}
                        aria-expanded={moreOpen}
                    >
                        <i className="fa-solid fa-ellipsis" />
                        <span>More</span>
                    </button>
                </div>
            </nav>
        </div>
    );
}
