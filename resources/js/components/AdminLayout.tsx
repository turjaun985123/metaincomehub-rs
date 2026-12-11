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

interface NavItem {
    href: string;
    label: string;
    icon: string;
}

/** Every admin section, in order. The desktop sidebar shows all of
 * them; the mobile tab bar keeps its four fixed tabs (Dashboard,
 * Orders, Coins, Broadcast) plus a "More" sheet with the rest —
 * Security lives in the sheet on mobile (user order 2026-12-09). */
const NAV: NavItem[] = [
    { href: '/admin/', label: 'Dashboard', icon: 'fa-solid fa-gauge-high' },
    { href: '/admin/orders/', label: 'Orders', icon: 'fa-solid fa-receipt' },
    { href: '/admin/coins/', label: 'Coins', icon: 'fa-solid fa-coins' },
    { href: '/admin/broadcast/', label: 'Broadcast', icon: 'fa-solid fa-tower-broadcast' },
    { href: '/admin/users/', label: 'Users', icon: 'fa-solid fa-users' },
    { href: '/admin/sessions/', label: 'Instagram', icon: 'fa-brands fa-instagram' },
    { href: '/admin/submissions/', label: 'Submissions', icon: 'fa-solid fa-file-arrow-up' },
    { href: '/admin/configs/', label: 'Configs', icon: 'fa-solid fa-sliders' },
    { href: '/admin/security/', label: 'Security', icon: 'fa-solid fa-shield-halved' },
];

const TAB_HREFS = ['/admin/', '/admin/orders/', '/admin/coins/', '/admin/broadcast/'];
const TABS: NavItem[] = NAV.filter((item) => TAB_HREFS.includes(item.href));
const MORE_LINKS: NavItem[] = NAV.filter((item) => !TAB_HREFS.includes(item.href));

const TITLES: Record<string, string> = {
    '/admin/': 'Dashboard',
    '/admin/orders/': 'Orders',
    '/admin/coins/': 'Coins',
    '/admin/broadcast/': 'Broadcast',
    '/admin/users/': 'Users',
    '/admin/sessions/': 'Instagram',
    '/admin/submissions/': 'Submissions',
    '/admin/configs/': 'Configs',
    '/admin/security/': 'Security',
};

/**
 * Admin shells — TWO responsive designs, one component (user order
 * 2026-12-09): below 1024px the panel is a mobile-app surface (slim top
 * app-bar + bottom tab bar + "More" sheet); at 1024px and up it becomes
 * a desktop admin (left sidebar with every section, top bar, wide
 * content). Switching is pure CSS breakpoints — no separate routes.
 * Neither shell renders the public site chrome (no .nav-glass navbar,
 * no .footer-glass footer); the public Layout is untouched. Theme
 * tokens are the project's own (dark #0a0e17 surfaces, mint #00e68a
 * accent, Space Grotesk/Outfit).
 */
export default function AdminLayout({ current, children }: { current: string; children: ReactNode }) {
    const { admin_user } = usePage<SharedProps>().props;
    const [moreOpen, setMoreOpen] = useState(false);
    const [pendingOrders, setPendingOrders] = useState<number | null>(null);

    // Realtime admin stream (SSE, user order 2026-12-11): the server
    // pushes `orders` (pending count + newest order id) and
    // `broadcast` (progress) events; the pending count drives the
    // Orders nav badge in both shells, and both events are re-emitted
    // as window events for pages that care (BroadcastShow). The
    // stream is bounded server-side; EventSource reconnects on its
    // own and the first event after reconnect is a fresh snapshot.
    // If the stream cannot open at all (old browser, tunnel quirk),
    // the panel simply behaves as before — no badge, pages poll or
    // refresh manually as they did.
    useEffect(() => {
        if (!admin_user || typeof EventSource === 'undefined') return;
        const source = new EventSource('/admin/events/');
        const onOrders = (event: MessageEvent) => {
            try {
                const data = JSON.parse(event.data) as { pending?: number };
                if (typeof data.pending === 'number') setPendingOrders(data.pending);
                window.dispatchEvent(new CustomEvent('mih:orders', { detail: data }));
            } catch {
                // Malformed event: ignore, the next snapshot corrects it.
            }
        };
        const onBroadcast = (event: MessageEvent) => {
            try {
                const data = JSON.parse(event.data) as { id?: number };
                window.dispatchEvent(new CustomEvent('mih:broadcast', { detail: data }));
            } catch {
                // Malformed event: ignore.
            }
        };
        source.addEventListener('orders', onOrders);
        source.addEventListener('broadcast', onBroadcast);
        return () => source.close();
    }, [admin_user]);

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

    const brand = (
        <span className="flex items-baseline gap-0.5">
            <span className="logo-text font-display text-base font-extrabold tracking-tight">MetaIncomeHub</span>
            <span className="logo-dot" />
        </span>
    );

    const userChip = admin_user && (
        <span className="admin-appbar-user" title={admin_user.email}>
            <span className="admin-appbar-avatar">{initial}</span>
            <span className="admin-appbar-name">{admin_user.name}</span>
        </span>
    );

    const logoutButton = (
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
    );

    return (
        <div className="admin-app">
            {/* Desktop sidebar (≥1024px; hidden on mobile) */}
            <aside className="admin-sidebar">
                <div className="admin-sidebar-brand">
                    {brand}
                    <span className="admin-appbar-section">Admin Panel</span>
                </div>
                <nav className="admin-sidebar-nav" aria-label="Admin sections">
                    {NAV.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            className={`admin-side-link${current === item.href ? ' active' : ''}`}
                        >
                            <i className={item.icon} />
                            {item.label}
                            {item.href === '/admin/orders/' && pendingOrders !== null && pendingOrders > 0 && (
                                <span className="admin-nav-badge" aria-label={`${pendingOrders} pending orders`}>
                                    {pendingOrders}
                                </span>
                            )}
                        </Link>
                    ))}
                </nav>
                <Link
                    href="/"
                    className="admin-side-link"
                    target="_blank"
                    rel="noopener noreferrer"
                    style={{ marginBottom: '0.75rem' }}
                >
                    <i className="fa-solid fa-globe" />
                    View public site
                    <i
                        className="fa-solid fa-arrow-up-right-from-square"
                        style={{ marginLeft: 'auto', fontSize: '0.7rem', color: 'var(--muted)' }}
                    />
                </Link>
                <div className="admin-sidebar-foot">
                    {userChip}
                    {logoutButton}
                </div>
            </aside>

            <div className="admin-shell-main">
                {/* Top bar (both shells) */}
                <header className="admin-appbar">
                    <div className="admin-appbar-inner">
                        <div className="admin-appbar-brand">
                            <span className="admin-appbar-brandmark">{brand}</span>
                            <span className="admin-appbar-section">{title}</span>
                        </div>
                        <div className="admin-appbar-actions">
                            {userChip}
                            {logoutButton}
                        </div>
                    </div>
                </header>

                {/* Content */}
                <main className="admin-main">{children}</main>
            </div>

            {/* More sheet — mobile only (sections that don't fit the tab bar) */}
            {moreOpen && (
                <>
                    <div className="admin-sheet-overlay" onClick={() => setMoreOpen(false)} aria-hidden="true" />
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
                        <Link
                            href="/"
                            className="admin-sheet-link"
                            onClick={() => setMoreOpen(false)}
                            target="_blank"
                            rel="noopener noreferrer"
                        >
                            <i className="fa-solid fa-globe" />
                            View public site
                            <i className="fa-solid fa-arrow-up-right-from-square admin-sheet-chevron" />
                        </Link>
                    </div>
                </>
            )}

            {/* Bottom tab bar — mobile only (hidden ≥1024px) */}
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
                            {item.href === '/admin/orders/' && pendingOrders !== null && pendingOrders > 0 && (
                                <span className="admin-nav-badge" aria-label={`${pendingOrders} pending orders`}>
                                    {pendingOrders}
                                </span>
                            )}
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
