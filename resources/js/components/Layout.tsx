import { Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState, type ReactNode } from 'react';

export interface SharedTelegramUser {
    first_name: string;
    last_name: string;
    username: string;
    telegram_id: number;
}

export interface SharedSocialLink {
    platform: string;
    url: string;
    icon_class: string;
}

interface SharedProps {
    telegram_user: SharedTelegramUser | null;
    social_links: SharedSocialLink[];
    [key: string]: unknown;
}

interface NavItem {
    href: string;
    label: string;
    icon: string;
}

/**
 * Site chrome — markup carried over from the original
 * `home/templates/home/base.html` (loader bar + overlay, ambient blobs,
 * grid pattern, glass navbar, slide-out mobile menu, glass footer).
 * The original's Telegram-guard scripts live server-side in the RS port
 * (telegram gate middleware); the WebApp ready/expand calls stay here.
 */
export default function Layout({ children }: { children: ReactNode }) {
    const { telegram_user, social_links } = usePage<SharedProps>().props;
    const [menuOpen, setMenuOpen] = useState(false);
    const [barWidth, setBarWidth] = useState(0);
    const [barActive, setBarActive] = useState(false);
    const [overlay, setOverlay] = useState<string | null>(null);
    const timer = useRef<ReturnType<typeof setInterval> | null>(null);
    const hideTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

    const navItems: NavItem[] = [
        { href: '/', label: 'Home', icon: 'fa-solid fa-home' },
        ...(telegram_user
            ? [
                  { href: '/api/auth/profile/', label: 'Profile', icon: 'fa-solid fa-user' },
                  { href: '/api/auth/history/', label: 'History', icon: 'fa-solid fa-clock-rotate-left' },
                  { href: '/payments/settings/', label: 'Payment Settings', icon: 'fa-solid fa-gear' },
              ]
            : []),
        { href: '/instagram-work/', label: 'Instagram Work', icon: 'fa-solid fa-camera' },
        { href: '/coins/', label: 'Coin', icon: 'fa-solid fa-coins' },
        { href: '/all-links/work-methods/', label: 'Work/Methods', icon: 'fa-solid fa-list-check' },
        { href: '/all-links/apks/', label: 'All APKs', icon: 'fa-solid fa-mobile-screen' },
        { href: '/all-links/channels/', label: 'Channels', icon: 'fa-solid fa-tower-broadcast' },
        { href: '/all-links/about-us/', label: 'About Us', icon: 'fa-solid fa-circle-info' },
    ];

    // Global loader bar — same behaviour as the original base template:
    // jumps in on navigation start, fills on finish, hides shortly after.
    useEffect(() => {
        const startBar = () => {
            if (hideTimer.current) clearTimeout(hideTimer.current);
            if (timer.current) clearInterval(timer.current);
            setBarActive(true);
            setBarWidth(30);
            let width = 30;
            timer.current = setInterval(() => {
                width = Math.min(width + 8, 85);
                setBarWidth(width);
                if (width >= 85 && timer.current) clearInterval(timer.current);
            }, 300);
        };
        const finishBar = () => {
            if (timer.current) clearInterval(timer.current);
            setBarWidth(100);
            hideTimer.current = setTimeout(() => {
                setBarActive(false);
                setBarWidth(0);
            }, 400);
        };
        const removeStart = router.on('start', startBar);
        const removeFinish = router.on('finish', finishBar);
        return () => {
            removeStart();
            removeFinish();
            if (timer.current) clearInterval(timer.current);
            if (hideTimer.current) clearTimeout(hideTimer.current);
        };
    }, []);

    // Full-page loader overlay (original: file forms / data-loader-message).
    useEffect(() => {
        const onShow = (event: Event) => {
            const detail = (event as CustomEvent<{ message?: string }>).detail;
            setOverlay(detail?.message || 'Loading…');
        };
        const onHide = () => setOverlay(null);
        window.addEventListener('mih:loader-show', onShow);
        window.addEventListener('mih:loader-hide', onHide);
        return () => {
            window.removeEventListener('mih:loader-show', onShow);
            window.removeEventListener('mih:loader-hide', onHide);
        };
    }, []);

    // Telegram WebApp chrome (original base template script).
    useEffect(() => {
        const tg = (window as unknown as { Telegram?: { WebApp?: Record<string, unknown> } }).Telegram?.WebApp;
        if (tg && typeof tg === 'object' && 'initData' in tg) {
            document.documentElement.classList.add('tg-webapp');
            (tg.ready as (() => void) | undefined)?.();
            (tg.expand as (() => void) | undefined)?.();
            (tg.setHeaderColor as ((c: string) => void) | undefined)?.('#0a0e17');
            (tg.setBackgroundColor as ((c: string) => void) | undefined)?.('#0a0e17');
        }
    }, []);

    // Mobile menu: Escape closes; body scroll locks while open.
    useEffect(() => {
        document.body.style.overflow = menuOpen ? 'hidden' : '';
        const onKey = (event: KeyboardEvent) => {
            if (event.key === 'Escape') setMenuOpen(false);
        };
        document.addEventListener('keydown', onKey);
        return () => {
            document.body.style.overflow = '';
            document.removeEventListener('keydown', onKey);
        };
    }, [menuOpen]);

    const year = new Date().getFullYear();
    const firstName = telegram_user?.first_name || '';

    return (
        <div className="relative flex min-h-screen flex-col">
            {/* Global Page Loader Bar */}
            <div className={`loader-bar${barActive ? ' active' : ''}`} id="globalLoaderBar">
                <div className="bar-slider" style={{ width: `${barWidth}%` }} />
            </div>

            {/* Reusable Full-Page Loader Overlay */}
            <div className={`loader-overlay${overlay ? ' active' : ''}`} id="globalLoaderOverlay">
                <div className="loader-spinner" />
                <div className="loader-text">{overlay || 'Loading…'}</div>
            </div>

            {/* Ambient Background */}
            <div className="ambient-bg" aria-hidden="true">
                <div className="blob blob-1" />
                <div className="blob blob-2" />
                <div className="blob blob-3" />
            </div>
            <div className="grid-pattern" aria-hidden="true" />

            {/* Mobile Menu Overlay */}
            <div
                className={`mobile-menu-overlay fixed inset-0 z-50 bg-black/60 backdrop-blur-sm lg:hidden${menuOpen ? ' open' : ''}`}
                onClick={() => setMenuOpen(false)}
                aria-hidden="true"
            />

            {/* Mobile Slide-out Menu */}
            <aside
                className={`mobile-menu fixed top-0 right-0 z-[60] flex h-full w-72 flex-col border-l border-white/10 bg-[#0f1520] lg:hidden${menuOpen ? ' open' : ''}`}
                aria-label="Mobile navigation"
            >
                <div className="flex items-center justify-between border-b border-white/10 px-6 py-5">
                    <span className="logo-text font-display text-lg font-bold tracking-tight">Menu</span>
                    <button
                        type="button"
                        className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 text-slate-400 transition-colors hover:border-[#00e68a]/40 hover:text-white"
                        onClick={() => setMenuOpen(false)}
                        aria-label="Close menu"
                    >
                        <i className="fa-solid fa-xmark" />
                    </button>
                </div>
                <nav className="flex-1 overflow-y-auto px-6 py-4">
                    {navItems.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            className="mobile-nav-link"
                            onClick={() => setMenuOpen(false)}
                        >
                            <i className={item.icon} />
                            {item.label}
                        </Link>
                    ))}
                </nav>
                <div className="border-t border-white/10 p-6">
                    {telegram_user ? (
                        <Link
                            href="/api/auth/profile/"
                            className="flex w-full items-center justify-center gap-2 rounded-xl bg-[#00e68a] px-5 py-3 font-display text-sm font-bold text-[#0a0e17] shadow-[0_4px_24px_rgba(0,230,138,0.3)]"
                            onClick={() => setMenuOpen(false)}
                        >
                            <i className="fa-solid fa-user" /> {firstName}
                        </Link>
                    ) : (
                        <Link
                            href="/require-telegram/"
                            className="flex w-full items-center justify-center gap-2 rounded-xl bg-[#00e68a] px-5 py-3 font-display text-sm font-bold text-[#0a0e17] shadow-[0_4px_24px_rgba(0,230,138,0.3)]"
                            onClick={() => setMenuOpen(false)}
                        >
                            Get Started <i className="fa-solid fa-arrow-right" />
                        </Link>
                    )}
                </div>
            </aside>

            {/* Navbar */}
            <header className="nav-glass fixed top-0 right-0 left-0 z-50">
                <div className="mx-auto max-w-7xl px-4 sm:px-6 lg:px-8">
                    <div className="flex h-16 items-center justify-between">
                        <Link href="/" className="flex items-baseline gap-0.5">
                            <span className="logo-text font-display text-xl font-extrabold tracking-tight sm:text-2xl">
                                MetaIncomeHub
                            </span>
                            <span className="logo-dot" />
                        </Link>

                        <nav className="hidden items-center gap-7 lg:flex" aria-label="Main navigation">
                            {navItems.map((item) => (
                                <Link key={item.href} href={item.href} className="nav-link">
                                    {item.label}
                                </Link>
                            ))}
                        </nav>

                        <div className="flex items-center gap-3">
                            {telegram_user ? (
                                <Link
                                    href="/api/auth/profile/"
                                    className="hidden items-center gap-2.5 rounded-full border border-white/10 bg-white/5 py-1.5 pr-4 pl-1.5 transition-all duration-200 hover:border-[#00e68a]/40 hover:bg-white/10 sm:flex"
                                >
                                    <span className="flex h-7 w-7 items-center justify-center rounded-full bg-[#00e68a] font-display text-xs font-extrabold text-[#0a0e17]">
                                        {firstName.charAt(0).toUpperCase()}
                                    </span>
                                    <span className="max-w-[100px] truncate text-sm font-semibold text-slate-200">
                                        {firstName}
                                    </span>
                                    <i className="fa-solid fa-chevron-down text-[10px] text-slate-500" />
                                </Link>
                            ) : (
                                <Link
                                    href="/require-telegram/"
                                    className="hidden items-center gap-2 rounded-xl bg-[#00e68a] px-5 py-2.5 font-display text-sm font-bold text-[#0a0e17] shadow-[0_4px_24px_rgba(0,230,138,0.3)] transition-all duration-200 hover:-translate-y-px hover:shadow-[0_6px_32px_rgba(0,230,138,0.45)] sm:inline-flex"
                                >
                                    Join Now <i className="fa-solid fa-arrow-right text-xs" />
                                </Link>
                            )}
                            <button
                                type="button"
                                className={`hamburger flex h-10 w-10 flex-col items-center justify-center gap-[5px] rounded-lg border border-white/10 lg:hidden${menuOpen ? ' active' : ''}`}
                                onClick={() => setMenuOpen((open) => !open)}
                                aria-label="Toggle menu"
                                aria-expanded={menuOpen}
                            >
                                <span />
                                <span />
                                <span />
                            </button>
                        </div>
                    </div>
                </div>
            </header>

            {/* Main Content */}
            <main className="content-wrapper flex-grow pt-16">
                <div className="mx-auto max-w-7xl px-4 py-8 sm:px-6 lg:px-8">{children}</div>
            </main>

            {/* Footer */}
            <footer className="footer-glass relative z-[1] mt-auto">
                <div className="mx-auto max-w-7xl px-4 py-12 sm:px-6 lg:px-8">
                    <div className="grid grid-cols-2 gap-8 md:grid-cols-4">
                        <div className="col-span-2 md:col-span-1">
                            <div className="mb-4 flex items-baseline gap-0.5">
                                <span className="logo-text font-display text-xl font-extrabold tracking-tight">
                                    MetaIncomeHub
                                </span>
                                <span className="logo-dot" />
                            </div>
                            <p className="mb-5 text-sm leading-relaxed text-slate-500">
                                Your trusted platform for earning through Instagram work and coin trading. Join
                                thousands of earners today.
                            </p>
                            {social_links.length > 0 && (
                                <div className="flex gap-2.5">
                                    {social_links.map((link) => (
                                        <a
                                            key={link.url}
                                            href={link.url}
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 bg-white/5 text-sm text-slate-400 transition-all duration-200 hover:border-[#00e68a]/50 hover:bg-[#00e68a]/10 hover:text-[#00e68a]"
                                            title={link.platform}
                                        >
                                            <i className={link.icon_class || 'fa-solid fa-link'} />
                                        </a>
                                    ))}
                                </div>
                            )}
                        </div>

                        <div>
                            <h4 className="mb-4 font-display text-sm font-bold tracking-wider text-slate-200 uppercase">
                                Quick Links
                            </h4>
                            <ul className="space-y-2.5">
                                <li>
                                    <Link href="/" className="footer-link">
                                        Home
                                    </Link>
                                </li>
                                <li>
                                    <Link href="/coins/" className="footer-link">
                                        Coins
                                    </Link>
                                </li>
                                <li>
                                    <Link href="/instagram-work/" className="footer-link">
                                        Instagram Work
                                    </Link>
                                </li>
                                <li>
                                    <Link href="/all-links/" className="footer-link">
                                        All Links
                                    </Link>
                                </li>
                            </ul>
                        </div>

                        <div>
                            <h4 className="mb-4 font-display text-sm font-bold tracking-wider text-slate-200 uppercase">
                                Resources
                            </h4>
                            <ul className="space-y-2.5">
                                {social_links.map((link) => (
                                    <li key={link.url}>
                                        <a
                                            href={link.url}
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            className="footer-link"
                                        >
                                            {link.platform}
                                        </a>
                                    </li>
                                ))}
                                <li>
                                    <Link href="/require-telegram/" className="footer-link">
                                        Telegram Bot
                                    </Link>
                                </li>
                            </ul>
                        </div>

                        <div>
                            <h4 className="mb-4 font-display text-sm font-bold tracking-wider text-slate-200 uppercase">
                                About
                            </h4>
                            <ul className="space-y-2.5">
                                <li>
                                    <Link href="/all-links/about-us/" className="footer-link">
                                        About Us
                                    </Link>
                                </li>
                                <li>
                                    <Link href="/all-links/work-methods/" className="footer-link">
                                        Work Methods
                                    </Link>
                                </li>
                                <li>
                                    <Link href="/all-links/apks/" className="footer-link">
                                        APK Downloads
                                    </Link>
                                </li>
                                <li>
                                    <Link href="/all-links/channels/" className="footer-link">
                                        Channels
                                    </Link>
                                </li>
                            </ul>
                        </div>
                    </div>

                    <div className="mt-10 flex flex-col items-center justify-between gap-3 border-t border-white/5 pt-6 sm:flex-row">
                        <p className="text-xs text-slate-600">© {year} MetaIncomeHub. All rights reserved.</p>
                        <p className="flex items-center gap-1.5 text-xs text-slate-600">
                            Built with <span className="inline-block h-1.5 w-1.5 rounded-full bg-[#00e68a]" /> for the
                            earning community
                        </p>
                    </div>
                </div>
            </footer>
        </div>
    );
}
