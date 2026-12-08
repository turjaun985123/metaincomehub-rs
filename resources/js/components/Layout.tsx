import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

const NAV = [
    { href: '/', label: 'Home', icon: 'fas fa-house' },
    { href: '/coins/', label: 'Coins', icon: 'fas fa-coins' },
    { href: '/instagram-work/', label: 'Instagram Work', icon: 'fab fa-instagram' },
    { href: '/all-links/', label: 'All Links', icon: 'fas fa-link' },
    { href: '/payments/settings/', label: 'Payments', icon: 'fas fa-wallet' },
    { href: '/api/auth/profile/', label: 'Profile', icon: 'fas fa-user' },
    { href: '/api/auth/history/', label: 'History', icon: 'fas fa-clock-rotate-left' },
];

/** Ported from the source `home/base.html`: ambient blobs, grid overlay,
 * glass surface, brand mint on dark — same theme for site and admin. */
export default function Layout({ children }: { children: ReactNode }) {
    return (
        <div className="relative min-h-screen bg-surface-900 font-sans text-[#e8ecf4]">
            <div className="ambient-bg" aria-hidden="true">
                <div className="blob blob-1" />
                <div className="blob blob-2" />
                <div className="blob blob-3" />
            </div>
            <div className="grid-pattern" aria-hidden="true" />

            <header className="relative z-10 border-b border-[rgba(107,122,153,0.15)] bg-[rgba(15,21,32,0.8)] backdrop-blur">
                <div className="mx-auto flex max-w-5xl items-center justify-between px-4 py-3">
                    <Link href="/" className="font-display text-lg font-extrabold tracking-tight">
                        Meta<span className="text-brand-500">Income</span>Hub
                    </Link>
                    <nav className="hidden items-center gap-1 md:flex">
                        {NAV.map((item) => (
                            <Link
                                key={item.href}
                                href={item.href}
                                className="rounded-lg px-3 py-1.5 text-sm font-medium text-[#6b7a99] transition hover:bg-surface-700 hover:text-[#e8ecf4]"
                            >
                                <i className={`${item.icon} mr-1.5 text-xs`} />
                                {item.label}
                            </Link>
                        ))}
                    </nav>
                </div>
                <nav className="flex gap-1 overflow-x-auto px-3 pb-2 md:hidden">
                    {NAV.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            className="rounded-lg bg-surface-700 px-3 py-1.5 text-xs font-medium whitespace-nowrap text-[#e8ecf4]"
                        >
                            <i className={`${item.icon} mr-1`} />
                            {item.label}
                        </Link>
                    ))}
                </nav>
            </header>

            <main className="relative z-10 mx-auto w-full max-w-5xl px-4">{children}</main>
        </div>
    );
}
