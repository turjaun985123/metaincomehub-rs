import { Head, Link } from '@inertiajs/react';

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

/** Instagram work — open sessions (source instagram_work/home.html).
 * Markup and classes are the template's own (see resources/css/app.css). */
export default function InstagramHome({ sessions }: Props) {
    return (
        <Layout>
            <Head title="Instagram Work | MetaIncomeHub" />
            <div className="ig-home">
                <div className="pt-6 pb-10 text-center">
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
                        style={{ fontSize: 'clamp(1.8rem, 5vw, 2.8rem)', color: 'var(--fg)', letterSpacing: '-0.5px' }}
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
                    <div className="sessions-grid">
                        {sessions.map((session) => (
                            <div key={session.id} className="session-card">
                                <div
                                    style={{
                                        display: 'flex',
                                        alignItems: 'flex-start',
                                        justifyContent: 'space-between',
                                        gap: '0.5rem',
                                    }}
                                >
                                    <h3>{session.title}</h3>
                                    <span className="badge-open">Open</span>
                                </div>

                                {session.description && (
                                    <div className="session-description">
                                        {session.description.split(/\s+/).slice(0, 20).join(' ')}
                                    </div>
                                )}

                                <div className="session-meta">
                                    <span>
                                        <i
                                            className="fas fa-calendar-day"
                                            style={{ color: 'var(--accent)', width: '14px' }}
                                        />
                                        Target Date: <strong>{session.target_date}</strong>
                                    </span>
                                    <span>
                                        <i className="fas fa-clock" style={{ color: 'var(--accent)', width: '14px' }} />
                                        Opens: <strong>{session.open_datetime}</strong>
                                    </span>
                                    <span>
                                        <i className="fas fa-clock" style={{ color: 'var(--muted)', width: '14px' }} />
                                        Closes: <strong>{session.close_datetime}</strong>
                                    </span>
                                </div>

                                <Link href={`/instagram-work/submit/${session.id}/`} className="btn-submit">
                                    Submit File <i className="fas fa-arrow-right text-xs" />
                                </Link>
                            </div>
                        ))}
                    </div>
                ) : (
                    <div className="empty-state">
                        <div className="empty-icon">
                            <i className="fas fa-lock" />
                        </div>
                        <h3>No Open Sessions</h3>
                        <p>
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
