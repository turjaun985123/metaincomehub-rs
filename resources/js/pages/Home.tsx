import { Head, Link } from '@inertiajs/react';

import Layout from '../components/Layout';

interface HomeButton {
    id: number;
    label: string;
    url: string;
    order: number;
    is_active: boolean;
}

interface Props {
    buttons: HomeButton[];
}

/** Source `home/home.html`: hero + CTA buttons (+ admin-defined HomeButtons). */
export default function Home({ buttons }: Props) {
    return (
        <Layout>
            <Head title="Home | MetaIncomeHub" />
            <div className="flex flex-col items-center justify-center px-4 py-12">
                <div className="w-full max-w-2xl text-center">
                    <div
                        className="mb-6 inline-flex items-center gap-2 rounded-full px-4 py-1.5 text-xs font-semibold"
                        style={{
                            background: 'var(--accent-dim)',
                            color: 'var(--accent)',
                            border: '1px solid rgba(0,230,138,0.2)',
                        }}
                    >
                        <span
                            className="inline-block h-1.5 w-1.5 rounded-full"
                            style={{ background: 'var(--accent)' }}
                        />
                        Earn Smarter. Not Harder.
                    </div>

                    <h1
                        className="mb-5 font-display leading-tight font-extrabold"
                        style={{ fontSize: 'clamp(1.8rem, 8vw, 3.5rem)', color: 'var(--fg)' }}
                    >
                        Welcome to{' '}
                        <span
                            style={{
                                background: 'linear-gradient(135deg, #00e68a, #70ffc5)',
                                WebkitBackgroundClip: 'text',
                                WebkitTextFillColor: 'transparent',
                                backgroundClip: 'text',
                                display: 'inline-block',
                            }}
                        >
                            MetaIncomeHub
                        </span>
                    </h1>

                    <p
                        className="mb-10 leading-relaxed"
                        style={{ fontSize: 'clamp(0.9rem, 3vw, 1.1rem)', color: 'var(--muted)' }}
                    >
                        Your all-in-one platform for discovering real online income methods, tools, and strategies that{' '}
                        <span style={{ color: 'var(--accent)' }}>actually work</span>.
                    </p>

                    <div className="flex w-full flex-col items-stretch gap-3">
                        <Link
                            href="/coins/"
                            className="inline-flex items-center justify-center gap-3 rounded-xl px-6 py-3.5 text-sm font-semibold"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            <i className="fas fa-coins" />
                            Coins Sell
                            <i className="fas fa-arrow-right text-xs opacity-70" />
                        </Link>
                        <Link
                            href="/instagram-work/"
                            className="inline-flex items-center justify-center gap-3 rounded-xl px-6 py-3.5 text-sm font-semibold"
                            style={{ background: 'var(--accent)', color: '#0a0e17' }}
                        >
                            <i className="fab fa-instagram" />
                            Instagram Work
                            <i className="fas fa-arrow-right text-xs opacity-70" />
                        </Link>
                        {buttons.map((button) => (
                            <a
                                key={button.id}
                                href={button.url}
                                className="inline-flex items-center justify-center gap-3 rounded-xl border border-[rgba(0,230,138,0.35)] px-6 py-3.5 text-sm font-semibold text-brand-400"
                            >
                                {button.label}
                                <i className="fas fa-arrow-right text-xs opacity-70" />
                            </a>
                        ))}
                    </div>
                </div>
            </div>
        </Layout>
    );
}
