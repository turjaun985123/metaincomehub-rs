import { Head, Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

interface Props {
    session: {
        id: number;
        title: string;
        description: string;
        target_date: string;
        open_datetime: string;
        close_datetime: string;
        is_active: boolean;
    };
}

/** Instagram work — session closed page (source instagram_work/closed.html).
 * The template's inline styles live as classes (.ig-result-*) in
 * resources/css/app.css. */
export default function InstagramClosed({ session }: Props) {
    return (
        <Layout>
            <Head title="Session Closed | MetaIncomeHub" />
            <div className="ig-result-wrap closed">
                <div className="ig-result-icon danger">
                    <i className="fas fa-lock" />
                </div>

                <h2>Session Closed</h2>

                <p className="ig-result-sub">
                    <strong>{session.title}</strong> is currently not accepting submissions.
                </p>

                <div className="ig-result-card">
                    <div className="ig-result-rows">
                        <div className="ig-result-row">
                            <i className="fas fa-circle-info" />
                            Status:
                            <strong className="danger">{session.is_active ? 'Outside open hours' : 'Inactive'}</strong>
                        </div>
                        <div className="ig-result-divider" />
                        <div className="ig-result-row">
                            <i className="fas fa-clock" />
                            Opens daily:
                            <strong>{session.open_datetime}</strong>
                        </div>
                        <div className="ig-result-divider" />
                        <div className="ig-result-row">
                            <i className="fas fa-clock" style={{ color: 'var(--muted)' }} />
                            Closes daily:
                            <strong>{session.close_datetime}</strong>
                        </div>
                    </div>
                </div>

                <div className="ig-result-notice">
                    <i className="fas fa-bell" style={{ marginRight: '0.4rem' }} />
                    Please check back during the open window to submit your file.
                </div>

                <Link href="/instagram-work/" className="ig-result-btn">
                    <i className="fas fa-arrow-left text-xs" />
                    Back to Sessions
                </Link>
            </div>
        </Layout>
    );
}
