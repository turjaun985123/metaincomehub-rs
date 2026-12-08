import { Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

interface Session {
    id: number;
    title: string;
    description: string;
    target_date: string;
    open_datetime: string;
    close_datetime: string;
}

interface Props {
    sessions: Session[];
}

/** Instagram work — open sessions (source home.html). */
export default function InstagramHome({ sessions }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-[900px]">
                <div className="pb-10 pt-6 text-center">
                    <div
                        className="mb-5 inline-flex items-center gap-2 rounded-full px-4 py-1.5 text-xs font-semibold"
                        style={{
                            background: 'var(--accent-dim)',
                            color: 'var(--accent)',
                            border: '1px solid rgba(0,230,138,0.2)',
                        }}
                    >
                        <i className="fab fa-instagram" /> Instagram Work
                    </div>
                    <h1
                        className="mb-3 font-display font-extrabold"
                        style={{ fontSize: 'clamp(1.8rem, 5vw, 2.8rem)', letterSpacing: '-0.5px' }}
                    >
                        Active{' '}
                        <span
                            style={{
                                background: 'linear-gradient(135deg, #00e68a, #70ffc5)',
                                WebkitBackgroundClip: 'text',
                                WebkitTextFillColor: 'transparent',
                                backgroundClip: 'text',
                            }}
                        >
                            Sessions
                        </span>
                    </h1>
                    <p style={{ color: 'var(--muted)', fontSize: '0.95rem' }}>
                        Select an open session below to submit your file.
                    </p>
                </div>

                {sessions.length > 0 ? (
                    <div className="grid gap-5 sm:grid-cols-2">
                        {sessions.map((session) => (
                            <div
                                key={session.id}
                                className="rounded-2xl p-5"
                                style={{ background: 'var(--card)', border: '1px solid var(--border)' }}
                            >
                                <div className="mb-2 flex items-start justify-between gap-2">
                                    <h3 className="font-display text-lg font-bold">{session.title}</h3>
                                    <span
                                        className="rounded-full px-2.5 py-0.5 text-xs font-bold"
                                        style={{ background: 'var(--accent-dim)', color: 'var(--accent)' }}
                                    >
                                        Open
                                    </span>
                                </div>
                                {session.description && (
                                    <p className="mb-3 text-sm" style={{ color: 'var(--muted)' }}>
                                        {session.description.split(/\s+/).slice(0, 20).join(' ')}
                                    </p>
                                )}
                                <div className="mb-4 flex flex-col gap-1.5 text-sm" style={{ color: 'var(--muted)' }}>
                                    <span>
                                        <i className="fas fa-calendar-day mr-2" style={{ color: 'var(--accent)' }} />
                                        Target Date:{' '}
                                        <strong style={{ color: 'var(--fg)' }}>{session.target_date}</strong>
                                    </span>
                                    <span>
                                        <i className="fas fa-clock mr-2" style={{ color: 'var(--accent)' }} />
                                        Opens: <strong style={{ color: 'var(--fg)' }}>{session.open_datetime}</strong>
                                    </span>
                                    <span>
                                        <i className="fas fa-clock mr-2" />
                                        Closes: <strong style={{ color: 'var(--fg)' }}>{session.close_datetime}</strong>
                                    </span>
                                </div>
                                <Link
                                    href={`/instagram-work/submit/${session.id}/`}
                                    className="block rounded-[10px] py-2.5 text-center font-display text-sm font-bold"
                                    style={{ background: 'var(--accent)', color: '#0a0e17' }}
                                >
                                    Submit File <i className="fas fa-arrow-right text-xs" />
                                </Link>
                            </div>
                        ))}
                    </div>
                ) : (
                    <div className="py-10 text-center">
                        <div
                            className="mx-auto mb-5 flex items-center justify-center rounded-[20px] text-3xl"
                            style={{ width: 64, height: 64, background: 'var(--accent-dim)', color: 'var(--accent)' }}
                        >
                            <i className="fas fa-lock" />
                        </div>
                        <h3 className="mb-2 font-display text-xl font-bold">No Open Sessions</h3>
                        <p className="text-sm" style={{ color: 'var(--muted)' }}>
                            There are no active submission windows right now.
                            <br />
                            Please check back later.
                        </p>
                    </div>
                )}
            </div>
        </Layout>
    );
}
